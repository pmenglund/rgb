"""Compare published Rust state with the actual door pixels in two inspected cartridges."""
import hashlib
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import time

import numpy as np

from frame_png import read_inspection
from game_inspection import load_layout, read_state
from pyboy import PyBoy


TOOLS = Path(__file__).resolve().parent
ROOT = TOOLS.parent
LIVE = runpy.run_path(str(TOOLS / "test-live-screen.py"))


def capture(game, proc, position, opened, after=-1):
    screen = game / "target/rgb-emulator/screen.png"

    def matches(record):
        if not record or record["emulator_frame"] <= after:
            return False
        state = record["state"]
        return (state["player_x"], state["player_y"], state["door_open"]) == (*position, opened)

    deadline = time.monotonic() + 45
    while time.monotonic() < deadline:
        if proc.poll() is not None:
            raise RuntimeError("game exited before the expected update")
        if screen.exists() and matches(read_inspection(screen.read_bytes())):
            reply = subprocess.check_output(["./tools/rgb-emulator", "--inspect"], cwd=game, text=True)
            record = json.loads(reply)
            image = Path(record.pop("screen"))
            if read_inspection(image.read_bytes()) != record:
                raise ValueError("inspection returned state and pixels from different captures")
            if matches(record):
                return record, image
        time.sleep(0.025)
    raise RuntimeError(f"did not observe {position}, door_open={opened}")


def doorway(pixels):
    # The aperture is the 8x8 cell at (9, 8) in the original Pressure Plate room.
    return pixels[64:72, 72:80]


def first_open_frame(package, closed_ref, open_ref, skip_redraw):
    # The live reader samples at 10 Hz. Replay every LCD tick separately to catch
    # a one-frame false positive that sampling or waiting for settling could hide.
    rom = package.read_bytes()
    layout = load_layout(package.with_suffix(".inspect.json"), rom)
    with package.open("rb") as stream:
        gb = PyBoy(stream, window="null", sound_emulated=False, log_level="ERROR",
                   color_palette=(0xffffff, 0xaaaaaa, 0x555555, 0))
        try:
            gb.set_emulation_speed(0)
            start = json.loads((ROOT / "docs/journal/P02/replay.json").read_text())["checks"][0]
            seen = False
            for _ in range(120):
                gb.tick()
                ready = hashlib.sha256(gb.screen.ndarray[:, :, 0].tobytes()).hexdigest() == start["screen_sha256"]
                record = read_state(gb, layout)
                if ready != (record is not None):
                    raise ValueError("first inspection state must coincide with the first room scanout")
                if not seen and ready:
                    if record["state"] != dict(game_update=1, player_x=6, player_y=8, door_open=False):
                        raise ValueError("unexpected first inspection state")
                    seen = True
            if not seen:
                raise ValueError("no initial inspection state")
            gb.button_press("right")
            gb.tick(5)
            gb.button_release("right")
            gb.tick(3)
            previous = read_state(gb, layout)
            if previous["state"]["door_open"] or previous["state"]["player_x"] != 7:
                raise ValueError("expected the player beside the unpressed plate")
            gb.button_press("down")
            for _ in range(12):
                gb.tick()
                record = read_state(gb, layout)
                actual = doorway(gb.screen.ndarray[:, :, 0])
                opened = record["state"]["door_open"]
                reference = open_ref if opened and not skip_redraw else closed_ref
                if not np.array_equal(actual, reference):
                    raise ValueError("display and snapshot disagree at the transition")
                if opened:
                    if (record["state"]["player_x"], record["state"]["player_y"]) != (7, 9):
                        raise ValueError("door opened without the player on the plate")
                    return record["emulator_frame"]
            raise ValueError("did not capture the first open update")
        finally:
            gb.stop(save=False)


def exercise(tmp, game, output, skip_redraw):
    labels = {r["checkpoint"]: r for r in json.loads(
        (ROOT / "docs/journal/P02/replay.json").read_text())["checks"]}
    open_ref = doorway(LIVE["screen_pixels"](ROOT / "docs/journal/P02/through-door.png"))
    with LIVE["session"](tmp, game, "--inspect") as proc:
        _, start = capture(game, proc, (6, 8), False)
        start_pixels = LIVE["screen_pixels"](start)
        if hashlib.sha256(start_pixels.tobytes()).hexdigest() != labels["start"]["screen_sha256"]:
            raise ValueError("closed-door reference is not the original starting frame")
        closed_ref = doorway(start_pixels)
        if np.array_equal(closed_ref, open_ref):
            raise ValueError("reference door appearances must differ")
        LIVE["send"](proc, "press right")
        capture(game, proc, (7, 8), False)
        LIVE["send"](proc, "release right")
        time.sleep(0.12)
        LIVE["send"](proc, "press down")
        first, first_shot = capture(game, proc, (7, 9), True)
        if not np.array_equal(doorway(LIVE["screen_pixels"](first_shot)), closed_ref if skip_redraw else open_ref):
            raise ValueError("the first inspected open update has the wrong door appearance")
        # Give the LCD further completed frames to show any pending redraw.
        record, shot = capture(game, proc, (7, 9), True, first["emulator_frame"] + 3)
        if record["state"]["game_update"] == first["state"]["game_update"]:
            raise ValueError("game did not publish another update")
        pixels = LIVE["screen_pixels"](shot)
        door = doorway(pixels)
        if np.array_equal(door, closed_ref):
            visible = "closed"
        elif np.array_equal(door, open_ref):
            visible = "open"
        else:
            raise ValueError("door pixels match neither reference")
        if visible != ("closed" if skip_redraw else "open"):
            raise ValueError(f"unexpected visible door: {visible}")
        canonical = pixels.copy()
        doorway(canonical)[:] = open_ref
        if hashlib.sha256(canonical.tobytes()).hexdigest() != labels["plate-opens-door"]["screen_sha256"]:
            raise ValueError("pixels outside the door differ from the original replay")
        image = output / "on-plate.png"
        image.write_bytes(shot.read_bytes())
        record.update(screen=image.name, visible_door=visible,
                      screen_sha256=hashlib.sha256(image.read_bytes()).hexdigest())

        LIVE["send"](proc, "quit")
        if proc.wait(timeout=10):
            raise RuntimeError("emulator did not exit cleanly")
    record["first_open_frame_in_tick_replay"] = first_open_frame(
        game / "target/inspection/pressure-plate.gb", closed_ref, open_ref, skip_redraw)
    (output / "observation.json").write_text(json.dumps(record, indent=2) + "\n")
    return record


def exercise_key(tmp, output):
    game = tmp / "Key game"
    subprocess.run(["cargo", "xtask", "new-game", game], cwd=ROOT, check=True)
    game = game.rename(tmp / "Moved key game")
    # Only the game rules and the Rust list of inspected fields change.
    def edit(path, before, after):
        source = path.read_text()
        if source.count(before) != 1:
            raise ValueError(f"starter authoring example no longer matches {path.name}")
        path.write_text(source.replace(before, after))

    rules = game / "src/game.rs"
    edit(rules, "    pub door_open: bool,", "    pub door_open: bool,\n    pub has_key: bool,")
    edit(rules, "            door_open: false,", "            door_open: false,\n            has_key: false,")
    edit(rules, "        self.player = next;",
         "        self.player = next;\n        if next == (7, 8) { self.has_key = true; }")
    edit(game / "src/inspect_fields.rs", "    door_open: bool = room.door_open,",
         "    door_open: bool = room.door_open,\n    has_key: bool = room.has_key,\n"
         "    inventory_code: u16 = if room.has_key { 0xabcd } else { 0x1234 },")

    output.mkdir(parents=True, exist_ok=True)
    checks = {r["checkpoint"]: r["screen_sha256"] for r in json.loads(
        (ROOT / "docs/journal/P02/replay.json").read_text())["checks"]}
    report = {}
    with LIVE["session"](tmp, game, "--inspect") as proc:
        for name, button, x, key, checkpoint in (
                ("before", None, 6, False, "start"),
                ("pickup", "right", 7, True, "approach"),
                ("return", "left", 6, True, "start")):
            if button:
                LIVE["send"](proc, f"press {button}")
            record, shot = capture(game, proc, (x, 8), False)
            if (record["state"]["has_key"] is not key
                    or record["state"]["inventory_code"] != (0xabcd if key else 0x1234)):
                raise ValueError(f"wrong inventory at {name}")
            pixels = LIVE["screen_pixels"](shot)
            if hashlib.sha256(pixels.tobytes()).hexdigest() != checks[checkpoint]:
                raise ValueError(f"wrong player image at {name}")
            saved = output / f"{name}.png"
            saved.write_bytes(shot.read_bytes())
            archived = saved.read_bytes()
            if read_inspection(archived) != record:
                raise ValueError("archived image does not contain the reported state")
            report[name] = dict(record, screen=saved.name,
                                screen_sha256=hashlib.sha256(archived).hexdigest())
            if button:
                LIVE["send"](proc, f"release {button}")
        LIVE["send"](proc, "quit")
        if proc.wait(timeout=10):
            raise RuntimeError("key game did not exit cleanly")

    rom = game / "target/inspection/pressure-plate.gb"
    layout = load_layout(rom.with_suffix(".inspect.json"), rom.read_bytes())
    if any(row["rom_sha256"] != layout["rom_sha256"] for row in report.values()):
        raise ValueError("captures do not identify the edited cartridge")
    if layout["fields"][-2:] != [dict(name="has_key", type="bool", offset=5),
                                 dict(name="inventory_code", type="u16le", offset=6)]:
        raise ValueError("field declaration missing from cartridge descriptor")
    # Check raw LCD frames around pickup, including ticks between live samples.
    with rom.open("rb") as stream:
        gb = PyBoy(stream, window="null", sound_emulated=False, log_level="ERROR",
                   color_palette=(0xffffff, 0xaaaaaa, 0x555555, 0))
        try:
            gb.set_emulation_speed(0)
            gb.tick(120)
            gb.button_press("right")
            for _ in range(12):
                state = read_state(gb, layout)["state"]
                key = state["has_key"]
                pixels = gb.screen.ndarray[:, :, 0]
                if hashlib.sha256(pixels.tobytes()).hexdigest() != checks["approach" if key else "start"]:
                    raise ValueError("inventory changed out of sync with the pickup frame")
                if key:
                    report["first_pickup_frame_in_tick_replay"] = gb.frame_count
                    break
                gb.tick()
            else:
                raise ValueError("pickup never appeared in the replay")
        finally:
            gb.stop(save=False)
    (output / "observation.json").write_text(json.dumps(report, indent=2) + "\n")
    edit(game / "src/inspect_fields.rs", "has_key: bool = room.has_key", "has_key: i8 = 0")
    invalid = subprocess.run(["cargo", "gb", "build"], cwd=game, text=True, capture_output=True,
                             env=dict(os.environ, RUSTFLAGS="--cfg rgb_inspect", CARGO_NET_OFFLINE="true"))
    if invalid.returncode == 0 or "inspection fields support bool, u8 and u16" not in invalid.stderr:
        raise ValueError("unsupported inspection field lacked the expected build error")
    print("Fresh Rust starter reported has_key=false, then true at pickup and true back at start.")


def verify(tmp, output):
    packages = []
    for label in ("control", "skipped-redraw"):
        game = tmp / label
        subprocess.run(["cargo", "xtask", "new-game", game], cwd=ROOT, check=True)
        fault = label == "skipped-redraw"
        if fault:
            src = game / "src/lib.rs"
            code = src.read_text()
            before = "let count = if was_open == room.door_open { 2 } else { 3 };"
            if code.count(before) != 1:
                raise ValueError("redraw fault no longer matches the game")
            src.write_text(code.replace(before, "let count = 2; // omit the third (door) write"))
        dest = output / label
        dest.mkdir(parents=True, exist_ok=True)
        record = exercise(tmp, game, dest, fault)
        package = game / "target/inspection/pressure-plate.gb"
        if record["rom_sha256"] != hashlib.sha256(package.read_bytes()).hexdigest():
            raise ValueError("reported ROM differs from the packaged game")
        packages.append(package)

    try:
        load_layout(packages[0].with_suffix(".inspect.json"), packages[1].read_bytes())
    except ValueError as error:
        if "another cartridge" not in str(error):
            raise
    else:
        raise ValueError("accepted a descriptor from the wrong build")
    exercise_key(tmp, output / "key")
    print("Both games published (7, 9), door_open=true. The control showed an open door; "
          "the skipped redraw still showed bars.")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        verify(Path(tmp).resolve(), Path(sys.argv[1]).resolve())
