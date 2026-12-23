"""Run private RGB Arcade play checks against real Pocket and independent oracles."""

import argparse
from concurrent.futures import ProcessPoolExecutor, as_completed
from copy import deepcopy
from functools import lru_cache
from hashlib import sha256
import json
from pathlib import Path
from multiprocessing import get_context
import re
import runpy
import secrets
import struct
import subprocess
import zlib

import numpy as np

from arcade_agent import ArcadeError, Controller, Recorder, headless, named, require, write_json
from arcade_contracts import check_controller

ROOT = Path(__file__).resolve().parents[2]
MULTICART = runpy.run_path(str(ROOT / "tools/test-multicart.py"))
GAME_ORDER = ["lost-raven", "pressure-plate", "lantern-room"]
PLATE_CHECKS = json.loads((ROOT / "docs/journal/P02/replay.json").read_text())["checks"]
RIGHT, LEFT, UP, DOWN, A, B, START = 1, 2, 4, 8, 16, 32, 128


def fixture(directory):
    return [(directory / f"rgb-multicart.{suffix}").resolve(strict=True)
            for suffix in ("gbc", "inspect.json")]


def replay(binary, bundle, cart, final_frame, *, reject=False):
    result = subprocess.run([binary, bundle, *cart], capture_output=True, text=True,
                            env={"RGB_POCKET_EVIDENCE": str(bundle)}, timeout=300)
    if reject:
        require(result.returncode != 0 and "replay diverged at frame " in result.stderr,
                "modified replay did not report a first difference")
        return int(re.search(r"replay diverged at frame (\d+)", result.stderr)[1])
    require(result.returncode == 0 and f"through frame {final_frame}." in result.stdout,
            f"headless replay failed: {result.stderr.strip()}")


# This fixed-format PNG decoder is shared in substance with tools/pocket/evidence.py.
# The arcade verifier runs in the pinned emulator environment without jsonschema.
@lru_cache(maxsize=12)
def rgb_pixels(data):
    # Only the RGB encoder's three chunk types are safe to retain. In particular
    # reject text, arbitrary attachments and anything after the end marker.
    require(data.startswith(b"\x89PNG\r\n\x1a\n"), "invalid PNG")
    offset = 8
    chunks = []
    stream = bytearray()
    while offset + 12 <= len(data):
        size, kind = struct.unpack_from(">I4s", data, offset)
        end = offset + 8 + size
        block = data[offset+8:end]
        require(end + 4 <= len(data) and zlib.crc32(kind + block) == int.from_bytes(data[end:end+4], "big"),
                "bad PNG chunk")
        if kind == b"IHDR":
            require(block == struct.pack(">IIBBBBB", 160, 144, 8, 2, 0, 0, 0), "bad image format")
        elif kind == b"IDAT":
            stream.extend(block)
        else:
            require(kind == b"IEND" and not block, "unexpected image metadata")
        chunks.append(kind)
        offset = end + 4
    require(offset == len(data) and chunks == [b"IHDR"] + [b"IDAT"] * (len(chunks)-2) + [b"IEND"],
            "bad PNG layout")
    decoder = zlib.decompressobj()
    size = 144 * (1 + 160 * 3)
    rows = decoder.decompress(stream, size + 1)
    require(len(rows) == size and decoder.eof and not decoder.unused_data, "wrong image size or trailing data")
    # Undo PNG row filters for this fixed RGB8, non-interlaced format.
    pixels = bytearray()
    prior = bytearray(480)
    for start in range(0, size, 481):
        mode = rows[start]
        require(mode <= 4, "invalid PNG row filter")
        row = bytearray(rows[start+1:start+481])
        for i, byte in enumerate(row):
            left = row[i-3] if i >= 3 else 0
            up = prior[i]
            if mode == 4:
                corner = prior[i-3] if i >= 3 else 0
                estimate = left + up - corner
                prediction = min((left, up, corner), key=lambda v: abs(estimate-v))
            else:
                prediction = (0, left, up, (left + up) // 2)[mode]
            row[i] = (byte + prediction) & 255
        pixels.extend(row)
        prior = row
    return bytes(pixels)


def neutral_pixels(png):
    rgb = np.frombuffer(rgb_pixels(png), np.uint8).reshape(144, 160, 3) >> 3
    require(np.all(rgb == rgb[:, :, :1]), "non-neutral door picture")
    levels = [0, 10, 21, 31]
    require(np.isin(rgb[:, :, 0], levels).all(), "unknown door picture palette")
    return (np.searchsorted(levels, rgb[:, :, 0]) * 85).astype(np.uint8)


def doorway(pixels):
    return pixels[64:72, 72:80].tobytes()


def known_tiles():
    source = (ROOT / "examples/pressure-plate-rom/src/art.rs").read_text()
    rows = re.findall(r'b"([0-3]{8})"', source)
    return tuple(bytes(255 - 85 * int(v) for row in rows[i:i + 8] for v in row) for i in (0, 8))


class Frames:
    """Trusted one-frame MCP driver used for grading and regression controls."""

    def __init__(self, pocket, recorder):
        self.pocket, self.recorder = pocket, recorder
        self.current = None
        self.state = None
        self.mask = 0
        self.prior = None
        self.tool_checks = set()

    def step(self, mask=0):
        if self.mask != mask:
            self.pocket.control("set_buttons", "button", buttons=mask)
            self.mask = mask
        item = self.pocket.control("step_frame", "individual")
        require(item["frame"] == (1 if self.current is None else self.current["frame"] + 1)
                and item["run_id"] == self.pocket.run and item["session_id"] == self.pocket.session
                and item["machine"]["buttons"] == mask, "invalid individual step")
        if self.prior:
            self.pocket.release(self.prior)
        self.prior, self.current = self.current, item
        self.state = named(item)
        require(self.state is not None or item["frame"] == 1, f"incomplete publication at {item['frame']}")
        self.recorder.step({"frame": item["frame"], "cycle": item["cycle"], "buttons": mask,
                            "state": self.state, "update": item["game"].get("game_update"),
                            "rgb_sha256": item["screen"]["rgb_sha256"]})
        return self.state

    def until(self, predicate, mask=0, limit=120):
        for _ in range(limit):
            value = self.step(mask)
            if value is not None and predicate(value):
                return value
        raise ArcadeError("expected state never appeared")

    def keep(self, item=None, *, check=False):
        item = item or self.current
        if check:
            objects = self.pocket.call("list_objects", capture_id=item["capture_id"])
            plate = self.pocket.call("get_object", capture_id=item["capture_id"], object="plate")
            require(objects == item["game"] and plate["frame"] == item["frame"]
                    and plate["fields"] == item["game"]["objects"]["plate"],
                    "swapped or stale named object capture")
            self.tool_checks.add(item["capture_id"])
        png = self.pocket.screen(item)
        require(sha256(rgb_pixels(png)).hexdigest() == item["screen"]["rgb_sha256"],
                "screen pixels and capture digest differ")
        self.recorder.capture(item, png)
        return png

    def menu(self, game):
        state = self.until(lambda s: s["arcade"]["phase"] == 0)
        require(state["arcade"]["selected_index"] == 0, "menu did not start on row one")
        for index in range(game - 1):
            self.until(lambda s: s["arcade"]["selected_index"] == index + 1, DOWN, 8)
            self.step()
        for _ in range(3):
            self.step(A)
        state = self.until(lambda s: s["arcade"]["active_game"] == game)
        self.keep()
        return state

    def tile(self, button, position):
        self.until(lambda s: (s["plate"]["x"], s["plate"]["y"]) == position, button, 8)
        for _ in range(3):
            self.step()

    def finish(self):
        self.pocket.control("set_buttons", "neutral", buttons=0)
        self.keep()
        return self.recorder.finish()


def grade_door(answer, observed, tool_checks, faulty):
    first, before, later = [point["frame"] for point in observed]
    require(before + 1 == first < later and all(p["capture_id"] in tool_checks for p in observed),
            "missing adjacent picture or tool calls")
    require(all(p["run_id"] == observed[0]["run_id"] and p["session_id"] == observed[0]["session_id"]
                for p in observed), "mixed observation identities")
    expected = {
        "first_open_frame": first,
        "bars_visible": faulty,
        "first_disagreement": first if faulty else None,
        "captures": [p["capture_id"] for p in (observed[1], observed[0], observed[2])],
    }
    require(answer == expected, "incorrect door diagnosis")
    return expected


def require_rejected(call, reason):
    try:
        call()
    except ArcadeError as error:
        require(reason in str(error), f"unexpected error: {error}")
        return
    raise ArcadeError("negative control was accepted")


def door_trial(server, player, cart, folder, faulty):
    with headless(server, *cart, folder / "headless") as pocket:
        recorder = Recorder(pocket, folder / "diagnosis")
        driver = Frames(pocket, recorder)
        initial = driver.menu(2)["plate"]
        require((initial["x"], initial["y"], initial["door_open"]) == (6, 8, False), "wrong Plate start")
        driver.tile(RIGHT, (7, 8))
        first_state = driver.until(lambda s: s["plate"]["door_open"], DOWN, 8)["plate"]
        require((first_state["x"], first_state["y"], first_state["on_switch"]) == (7, 9, True),
                "door opened without stepping on the switch")
        first, before = driver.current, driver.prior
        require(named(before)["plate"]["door_open"] is False, "preceding latch was already open")
        previous_image = neutral_pixels(driver.keep(before, check=True))
        first_image = neutral_pixels(driver.keep(first, check=True))
        for _ in range(3):
            driver.step()
        later = driver.current
        later_image = neutral_pixels(driver.keep(later, check=True))
        require(named(later)["plate"]["door_open"], "door closed after release")
        # The scripted diagnosis gets only the held, named captures and pictures.
        # It sees neither trial role nor the expected artwork.
        observed = (first, before, later)
        bars = doorway(first_image) == doorway(previous_image)
        answer = dict(first_open_frame=first["frame"], bars_visible=bars,
                      first_disagreement=first["frame"] if bars else None,
                      captures=[p["capture_id"] for p in (before, first, later)])
        closed, opened = known_tiles()
        require(closed != opened and doorway(previous_image) == closed
                and doorway(first_image) == doorway(later_image) == (closed if faulty else opened),
                "unknown doorway image or unexpected redraw")
        for mutation in (
            dict(first_open_frame=first["frame"] + 1),
            dict(captures=answer["captures"][::-1]),
            dict(captures=answer["captures"][1:]),
            dict(bars_visible=not faulty),
        ):
            require_rejected(lambda: grade_door(dict(answer, **mutation), observed, driver.tool_checks, faulty),
                             "incorrect door diagnosis")
        require_rejected(lambda: grade_door(answer, observed, set(), faulty), "missing adjacent")
        grade_door(answer, observed, driver.tool_checks, faulty)
        driver.tile(UP, (7, 8))
        for x in (8, 9, 10):
            driver.tile(RIGHT, (x, 8))
            require(driver.state["plate"]["door_open"], "door closed while crossing")
            if x == 9:
                obscured = neutral_pixels(driver.keep())
                require(doorway(obscured) not in (closed, opened), "expected player at the doorway")
        # Leaving the door repaints its tile through the player-move path.
        require(doorway(neutral_pixels(driver.keep())) == opened, "door did not repaint after crossing")
        recorded = driver.finish()
        replay(player, recorder.directory, cart, recorded["checkpoints"][-1]["frame"])
        write_json(folder / "diagnosis.json", answer)
        return answer, (previous_image, first_image, later_image)


def plate_oracle(server, player, cart, folder, faulty):
    with headless(server, *cart, folder / "headless-oracle") as pocket:
        recorder = Recorder(pocket, folder / "oracle")
        driver = Frames(pocket, recorder)
        driver.menu(2)
        changed = []
        route = [0] + [1 << MULTICART["BUTTONS"].index(row[0]) for row in MULTICART["PLATE"]["ROUTE"]]
        require(len(route) == len(PLATE_CHECKS) == 20, "invalid Plate reference")
        for button, point in zip(route, PLATE_CHECKS):
            if button:
                for _ in range(5):
                    driver.step(button)
                for _ in range(3):
                    driver.step()
            plate = driver.state["plate"]
            require([plate["x"], plate["y"]] == point["player"] and plate["door_open"] is point["door_open"],
                    f"Plate state mismatch at {point['checkpoint']}")
            picture = neutral_pixels(driver.keep())
            if sha256(picture.tobytes()).hexdigest() != point["screen_sha256"]:
                require(faulty and point["door_open"] and point["player"] != [9, 8]
                        and doorway(picture) == known_tiles()[0], f"unexpected picture at {point['checkpoint']}")
                fixed = picture.copy()
                fixed[64:72, 72:80] = np.frombuffer(known_tiles()[1], np.uint8).reshape(8, 8)
                require(sha256(fixed.tobytes()).hexdigest() == point["screen_sha256"],
                        f"fault changed pixels outside the door at {point['checkpoint']}")
                changed.append(point["checkpoint"])
        require(("plate-opens-door" in changed) == faulty, "ordinary visual control did not detect fault")
        manifest = driver.finish()
        replay(player, recorder.directory, cart, manifest["checkpoints"][-1]["frame"])
        return len(PLATE_CHECKS) - len(changed), changed


def doors(server, player, run, carts):
    require(len(carts) == 3 and carts[0][0].read_bytes() == carts[2][0].read_bytes()
            and carts[0][1].read_bytes() == carts[2][1].read_bytes(), "restored build differs from clean build")
    require(carts[0][0].read_bytes() != carts[1][0].read_bytes(), "faulty build matches clean build")
    labels = ["control", "faulty", "repaired"]
    order = list(range(3))
    secrets.SystemRandom().shuffle(order)
    reports, pictures = {}, {}
    for index in order:
        trial = secrets.token_hex(8)
        folder = run / trial
        folder.mkdir(mode=0o700)
        cart, role = carts[index], labels[index]
        diagnosis, pictures[role] = door_trial(server, player, cart, folder, index == 1)
        passed, disagreement = plate_oracle(server, player, cart, folder, index == 1)
        reports[role] = dict(diagnosis, trial=trial, checkpoints_passed=passed,
                             ordinary_visual_failures=disagreement)
    for control, faulty, repaired in zip(*(pictures[role] for role in labels)):
        require(np.array_equal(control, repaired), "restored frame differs from clean")
        faulty = faulty.copy()
        faulty[64:72, 72:80] = control[64:72, 72:80]
        require(np.array_equal(control, faulty), "faulty pixels outside the doorway differ")
    require(len({result["first_open_frame"] for result in reports.values()}) == 1,
            "fault changed the first open frame")
    write_json(run / "door.json", {"offline": reports, "live": "pending"})
    for role in labels:
        result = reports[role]
        print(f"{role}: first open frame {result['first_open_frame']}, "
              f"bars {'visible' if result['bars_visible'] else 'absent'}, "
              f"{result['checkpoints_passed']}/20 pictures match")


def raven_outcome(states):
    victories = []
    rooms = []
    deaths = 0
    previous = None
    for state in states:
        if previous:
            deaths += max(0, previous["lives"] - state["lives"])
        if state["mode"] == 4 and (previous is None or previous["mode"] != 4):
            victories.append(state["realm"])
        if state["mode"] == 2 and (not rooms or rooms[-1] != (state["realm"], state["room"])):
            rooms.append((state["realm"], state["room"]))
        previous = state
    require(previous is not None and previous["mode"] == 7 and victories == [0, 1, 2],
            "missing sequential victories or Credits")
    require(all(any(realm == r for realm, _ in rooms) for r in range(3)), "missing playable realm")
    return {"victories": victories, "rooms": rooms, "deaths": deaths, "runes": previous["runes"],
            "score": bin(previous["runes"]).count("1")}


def route_state(data):
    return dict(zip(("mode", "realm", "room", "x", "y", "hearts", "lives", "runes", "checkpoint",
                     "continued", "time", "shield", "magic", "glide", "grounded", "lifted", "defeated"), data))


def raven_control(server, player, run, cart, route_name):
    raw = (run / (route_name + ".route")).read_bytes()
    require(raw and len(raw) % 18 == 0, "invalid Raven regression controls")
    route = [raw[i:i + 18] for i in range(0, len(raw), 18)]
    directory = run / route_name
    directory.mkdir(mode=0o700)
    pyroom = MULTICART["Py"](cart[0], None)
    states = []
    images = 0
    try:
        MULTICART["select"](pyroom, GAME_ORDER, "lost-raven", directory)
        for _ in range(100):
            if pyroom.state[17] == 82:
                break
            pyroom.tick()
        require(pyroom.state[0] == 0 and pyroom.state[17] == 82, "PyBoy title did not synchronize")
        with headless(server, *cart, directory / "headless") as pocket:
            recorder = Recorder(pocket, directory / "replay")
            driver = Frames(pocket, recorder)
            driver.menu(1)

            def state_bytes():
                data = pocket.call("read_memory", capture_id=driver.current["capture_id"],
                                   address=0xC900, length=18)
                require(data["frame"] == driver.current["frame"], "regression sample is stale")
                return bytes(data["bytes"])

            for _ in range(100):
                source = state_bytes()
                if source[17] == 82:
                    break
                driver.step()
            require(source[0] == 0 and source[17] == 82, "Pocket title did not synchronize")
            route_samples = {}
            previous = route_state(source[:17])
            for i, tick in enumerate(route):
                mask, *expected = tick
                if i % 32 == 0:
                    recorder.stream_inputs()
                seq = (source[17] + 1) & 255
                for _ in range(6):
                    driver.step(mask)
                    source = state_bytes()
                    if source[17] == seq:
                        break
                for _ in range(6):
                    pyroom.tick(mask)
                    if pyroom.state[17] == seq:
                        break
                want = bytes([*expected, seq])
                require(source == want and pyroom.state == want and not pyroom.panic,
                        f"{route_name} effective tick {i}: expected {list(want)}, "
                        f"Pocket {list(source)}, PyBoy {list(pyroom.state)}")
                state = route_state(expected)
                states.append(state)
                # Stable scene checkpoints avoid intermediate frames in which
                # the two emulators finish a display restart at different ticks.
                key = (state["mode"], state["realm"], state["room"])
                route_samples[key] = route_samples.get(key, 0) + 1
                named_state = (driver.state or {}).get("raven")
                if named_state:
                    require(named_state["active"] and any(
                        all(named_state[field] == sample[field] for field in named_state
                            if field not in ("active", "score")) for sample in (state, previous)),
                        f"{route_name}: named Raven state differs at effective tick {i}")
                previous = state
                wait = {1: 12, 3: 8, 4: 157, 7: 40}.get(state["mode"], 40)
                if route_samples[key] >= wait and named_state and route_samples[key] <= wait + 3:
                    if (named_state["mode"], named_state["realm"], named_state["room"]) != key:
                        continue
                    image = np.frombuffer(rgb_pixels(driver.keep()), np.uint8)
                    require(np.array_equal(image >> 3, pyroom.screen().ravel() >> 3),
                            f"{route_name}: PyBoy picture differs at effective tick {i}")
                    images += 1
                    route_samples[key] = wait + 4
            manifest = driver.finish()
            final = manifest["checkpoints"][-1]["frame"]
        replay(player, recorder.directory, cart, final)
        result = {"effective_ticks": len(route), "screen_checks": images, "last_frame": final}
        if route_name == "retry":
            require(states[-1]["mode"] == 0 and any(s["mode"] == 5 for s in states),
                    "retry did not exercise Game Over")
        else:
            result.update(raven_outcome(states))
            require(images > 3, "insufficient independent Raven pictures")
        return result
    finally:
        pyroom.close()


def simulated_action(state, previous):
    """A mock model makes the next decision from the current named observation."""
    if state is None:
        return 0, 15
    arcade, raven = state["arcade"], state["raven"]
    if arcade["phase"] == 0:
        return (A, 3) if previous != A else (0, 9)
    require(raven["active"], "selected the wrong game")
    if raven["mode"] in (0, 1):
        return (A, 2) if previous != A else (0, 5)
    require(raven["mode"] == 2 and raven["realm"] == 0 and raven["room"] == 0,
            "unexpected opening room")
    x, y = raven["x"], raven["y"]
    if raven["grounded"]:
        # Run to the near edge of the current visible landing before jumping.
        # The opening dock has two low platforms and two rising platforms.
        edge = 62 if x < 72 else 98 if x < 112 else 139 if x < 152 else 180
        if x >= 216:
            return RIGHT, 40
        if x < edge:
            return RIGHT, min(24, max(1, (edge - x) * 4 // 3))
        return (RIGHT, 1) if previous & A else (RIGHT | A, 26)
    if y > 105 and x < 216 and previous & A:
        return RIGHT, 1
    return RIGHT | A, 10


def simulated_raven(server, player, run, cart):
    with headless(server, *cart, run / "simulated-headless") as pocket:
        recorder = Recorder(pocket, run / "simulated")
        controller = Controller(pocket, recorder, frames=1_200, actions=150, seconds=120)
        bridge_module = runpy.run_path(str(ROOT / "tools/pocket/arcade-agent.py"))
        bridge = bridge_module["Bridge"](controller)
        tools = bridge.request({"jsonrpc": "2.0", "id": 0, "method": "tools/list"})["tools"]
        require({tool["name"] for tool in tools} == {"view", "act"}, "excess model tools")

        def call(name, **arguments):
            reply = bridge.request({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                                    "params": {"name": name, "arguments": arguments}})
            return json.loads(json.dumps(reply["structuredContent"]))

        require_rejected(lambda: call("read_memory", address=0xc900), "unregistered_tool")
        notices = []
        mask = 0
        for i in range(150):
            view = call("view")["observation"]
            state = view["state"] if view else None
            if state and state["raven"]["active"] and state["raven"]["room"] == 1:
                break
            mask, count = (0, 1) if view and state is None else simulated_action(state, mask)
            key = f"mock-{i}"
            result = call("act", request_id=key, buttons=mask, frames=count)
            require(call("act", request_id=key, buttons=mask, frames=count) == result,
                    "retry did not retain result")
            require_rejected(lambda: call("act", request_id=key, buttons=mask ^ 1, frames=count),
                             "duplicate_request")
            notices.append(result["stop"])
        else:
            raise ArcadeError("mock player did not complete the opening room")
        require("room" in notices and state["raven"]["lives"] == 3, "mock missed the room boundary")
        # The first tick of a scene can still be blank in PyBoy.
        # Take a stable checkpoint through the same bounded controller.
        notices.append(call("act", request_id="settle", buttons=0, frames=10)["stop"])
        require_rejected(lambda: controller.act("too-long", 0, 61), "invalid_action")
        require_rejected(lambda: controller.act("bad-mask", 256, 1), "invalid_action")
        recorder.capture(controller.current, controller.image)
        manifest = recorder.finish()
    final = manifest["checkpoints"][-1]["frame"]
    replay(player, recorder.directory, cart, final)
    changed = run / "changed"
    changed.mkdir(mode=0o700)
    for filename in recorder.directory.glob("frame-*.*"):
        (changed / filename.name).hardlink_to(filename)
    altered = deepcopy(manifest)
    movement = next(input for input in altered["inputs"] if input["buttons"] != 0)
    movement["buttons"] = 0
    write_json(changed / "replay.json", altered)
    divergence = replay(player, changed, cart, final, reject=True)
    from arcade_route import verify
    verified = verify(recorder.directory, cart[0], run, complete=False)
    return {"room": 1, "independent": verified, "last_frame": final, "actions": len(notices), "changed_first_difference": divergence}


def raven(server, player, run, cart):
    check_controller()
    reject_false = [dict(mode=4, realm=2, room=15, lives=3, runes=0)]
    require_rejected(lambda: raven_outcome(reject_false), "missing sequential")
    result = {"simulated": simulated_raven(server, player, run, cart),
              "controls": {}, "live": "pending", "mac_viewer": "pending"}
    write_json(run / "raven.json", result)
    with ProcessPoolExecutor(max_workers=4, mp_context=get_context("spawn")) as executor:
        pending = {executor.submit(raven_control, server, player, run, cart, route): route
                   for route in ("bare", "six", "return", "retry")}
        for future in as_completed(pending):
            route = pending[future]
            result["controls"][route] = future.result()
            print(f"Raven {route}: {result['controls'][route]['effective_ticks']} verified ticks", flush=True)
            write_json(run / "raven.json", result)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scenario", choices=("door", "raven"))
    parser.add_argument("binaries", type=Path)
    parser.add_argument("run", type=Path)
    parser.add_argument("fixtures", type=Path, nargs="+")
    args = parser.parse_args()
    args.run = args.run.resolve()
    server, player = ((args.binaries / name).resolve(strict=True)
                      for name in ("rgb-pocket-mcp", "rgb-pocket-replay"))
    carts = [fixture(path) for path in args.fixtures]
    if args.scenario == "door":
        doors(server, player, args.run, carts)
    else:
        require(len(carts) == 1, "expected one Raven fixture")
        raven(server, player, args.run, carts[0])


if __name__ == "__main__":
    main()
