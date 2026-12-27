"""Offline end-to-end tests for the installed CLI, using a disposable relay game."""
# SPDX-License-Identifier: MIT
from contextlib import contextmanager
from copy import deepcopy
from http.client import HTTPConnection
import json
import os
from pathlib import Path
import select
import signal
import subprocess
import sys
from urllib.parse import urlsplit


@contextmanager
def session(game, rgb, env, *args):
    with subprocess.Popen([rgb, *args, "--no-open"], cwd=game, env=env, text=True,
                          stdout=subprocess.PIPE, start_new_session=True) as child:
        try:
            if not select.select([child.stdout], [], [], 180)[0]:
                raise ValueError(f"Timed out starting {args}")
            addr = urlsplit(child.stdout.readline().strip())
            assert addr.hostname == "127.0.0.1" and addr.fragment

            def send(data=None, status=200, key=addr.fragment, origin=None):
                api = "/world" if args[0] == "edit" else "/frame"
                client = HTTPConnection(addr.hostname, addr.port, timeout=30)
                try:
                    client.request("GET" if data is None else "POST", api,
                                   None if data is None else json.dumps(data),
                                   {"Content-Type": "application/json", "X-RGB": key,
                                    "Origin": origin or "http://" + addr.netloc})
                    reply = client.getresponse()
                    body = json.loads(reply.read())
                    assert reply.status == status, (reply.status, str(body)[:200])
                    return body
                finally:
                    client.close()
            yield send
        finally:
            if child.poll() is None:
                os.killpg(child.pid, signal.SIGINT)
                try:
                    child.wait(timeout=6)
                except subprocess.TimeoutExpired:
                    os.killpg(child.pid, signal.SIGKILL)


def exercise(game, rgb, env):
    def run(*args):
        return subprocess.check_output([rgb, *args], cwd=game, env=env, timeout=180)

    # Replay every input with the Rust core and compare each captured screen
    # against the independent PyBoy run, on both inspected and production ROMs.
    slug = json.loads((game/"target/cartridge/build.json").read_bytes())["file"][:-3]
    manifest = Path(rgb).resolve().parent/"studio/Cargo.toml"
    if not manifest.exists():
        manifest = Path(rgb).resolve().parents[1]/"tools/studio/Cargo.toml"
    def check(name):
        subprocess.run(["cargo", "test", "--release", "--offline", "--locked", "--manifest-path",
                        manifest, "--lib", "route::" + name, "--", "--exact", "--ignored"],
                       cwd=manifest.parent, check=True, timeout=240,
                       env=dict(env, RGB_RELAY_TEST=str(game),
                                CARGO_TARGET_DIR=str(game/"target/studio-tests")))

    check("beacon_shift")
    world = game/"assets/studio.json"
    original = world.read_bytes()
    reordered = json.loads(original)
    rooms = reordered["rooms"]
    rooms.append(rooms.pop(1))
    try:
        world.write_text(json.dumps(reordered))
        run("build")
        run("test", "tests/smoke.json")
        check("moved_intake")
    finally:
        world.write_bytes(original)
    run("build")
    run("test", "tests/smoke.json")
    report = json.loads(run("stats", "--frames", "12", "--json"))
    assert report["frames"] == 12 and report["cartridge"] == 65536
    assert 0 < report["static_wram"] < report["wram_max"]
    assert 0 < report["rom"] < report["fixed_max"]
    assert report["sample"]["sprites"] == report["sample"]["line"] == 1
    assert report["sample"]["normal"] == report["sample"]["longest"] == 70224
    with session(game, rgb, env, "debug") as send:
        send(status=403, key="wrong")
        send({}, 403, origin="https://untrusted.invalid")
        send({"address": 0xffc1}, 400)
        send({"frames": 121}, 400)
        initial = send()
        assert initial["state"]["column"] == 2
        assert send({"frames": 1})["frame"] == 1
        result = send(dict(frames=30, mask=1, address=0xc000, field="column", value=3))
        assert result["stopped"] and 0 < result["advanced"] < 30
        assert result["state"]["column"] == 3 and len(result["memory"]) == 64
        assert result["registers"]["PC"] and result["image"].startswith("data:image/png;base64,")
    with session(game, rgb, env, "record", "operator") as send:
        send({"action": "save"}, 400)
        send(dict(frames=4))
        send(dict(action="mark"))
        send(dict(frames=5, mask=1))
        send(dict(frames=5, mask=1))
        assert send(dict(action="save")) == {"checkpoints": 2, "saved": True}
        send(dict(action="save"), 400)
    route = json.loads((game/"tests/operator.json").read_bytes())
    assert [s["frames"] for s in route] == [4, 10]
    assert route[1]["buttons"] == ["right"] and route[1]["expect"]["column"] > 2
    run("test", "tests/operator.json")
    # Replay the same recording and unchanged dock reference in dual-mode.
    config = game / "rgb.toml"
    original_config = config.read_text()
    try:
        config.write_text(original_config.replace('target = "dmg"', 'target = "hybrid"'))
        run("test", "tests/operator.json", "tests/smoke.json")
        assert (game / f"target/inspection/{slug}.gbc").read_bytes()[0x143] == 0x80
    finally:
        config.write_text(original_config)
    with session(game, rgb, env, "record", "reserved") as send:
        send(dict(frames=4))
        occupied = game/"tests/golden/reserved-4.png"
        occupied.write_bytes(b"keep")
        send(dict(action="save"), 409)
        assert occupied.read_bytes() == b"keep" and not (game/"tests/reserved.json").exists()
    world = game/"assets/studio.json"
    before = world.read_bytes()
    with session(game, rgb, env, "edit") as send:
        doc = send()
        original = deepcopy(doc)
        for field, value, expected in (
            ("target", "Missing", "target: missing room Missing"),
            ("give", 3, "need/give: a lamp cannot be both on and off"),
            ("locked", "bad", "locked: use uppercase"),
        ):
            bad = deepcopy(doc)
            bad["world"]["rooms"][0]["objects"][-1][field] = value
            diagnostic = send(bad, 400)
            assert "Dock object 5 (door): " + expected in diagnostic, diagnostic
            assert before == world.read_bytes()
            cartridge = game / "target/cartridge" / (slug + ".gb")
            playable = cartridge.read_bytes()
            try:
                world.write_text(json.dumps(bad["world"]))
                result = subprocess.run([rgb, "build"], cwd=game, env=env, text=True,
                                        capture_output=True, timeout=120)
                assert result.returncode and diagnostic in result.stderr, result.stderr
                assert cartridge.read_bytes() == playable
            finally:
                world.write_bytes(before)
        data = doc["world"]
        data["rooms"][0]["spawn"] = [4, 9]
        data["art"][32] = "3"*64
        data["frames"] = 1
        data["rooms"].append(dict(data["rooms"][0], name="Annex", objects=[], id=data["next_id"]))
        data["next_id"] += 1
        data["rooms"][0]["objects"][-1]["target"] = "Annex"
        send(doc)
        send(original, 409)
        assert len(send()["world"]["rooms"]) == 11
    (game/"tests/moved.json").write_text('[{"frames":6,"expect":{"column":4}}]')
    run("test", "tests/moved.json")
    assert (game/"assets/tiles.bin").read_bytes()[512:528] == bytes([255])*16
    assert (game/"assets/cells.bin").stat().st_size == 11*360
    world.write_bytes(before)
    print("Verified world, animation, debugger, performance and recorded screenshot replays")


if __name__ == "__main__":
    exercise(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), dict(os.environ, CARGO_NET_OFFLINE="true"))
