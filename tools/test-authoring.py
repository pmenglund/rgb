"""Exercise authoring commands in disposable projects with no hardware access."""
# SPDX-License-Identifier: MIT
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import time

import numpy as np
from frame_png import read_inspection, write_capture
from test_adventure import verify_player, verify_saves

ROOT = Path(__file__).resolve().parents[1]
RGB = Path(sys.argv[1]).resolve() if len(sys.argv) >= 2 else ROOT / "tools/rgb-legacy"
ENV = dict(os.environ, CARGO_NET_OFFLINE="true")
ENV.pop("CARGO_TARGET_DIR", None)


def call(game, *args, failure=None):
    result = subprocess.run([RGB, *args], cwd=game, env=ENV, capture_output=True, text=True, timeout=180)
    if (result.returncode == 0) != (failure is None) or (failure and failure not in result.stderr):
        raise RuntimeError(f"{args}: {result.stdout} {result.stderr}")
    return result.stdout


def reload_game(game):
    # Keep the real watcher and toolchain. Substitute a long-lived player process.
    stub = game / "Test Player.app/Contents/MacOS/RGBPocket"
    stub.parent.mkdir(parents=True)
    stub.write_text('''#!/bin/sh
set -eu
case "$1" in
    --rom) rom=$2 ;;
    -B) rom=$3 ;;
    *) exit 2 ;;
esac
test -f "$rom"
echo "$$ $1" >> starts
exec sleep 120
''')
    stub.chmod(0o700)
    env = dict(ENV, RGB_POCKET_APP=str(game / "Test Player.app"), RGB_EMULATOR_PYTHON=str(stub))
    log = game / "watch.log"
    starts = game / "starts"

    def wait(path, text, count=1):
        deadline = time.monotonic() + 45
        while time.monotonic() < deadline and proc.poll() is None:
            if path.exists() and path.read_text().count(text) >= count:
                return
            time.sleep(0.1)
        raise ValueError(f"watcher did not produce {text!r}: {log.read_text()}")

    with log.open("w") as output:
        proc = subprocess.Popen([RGB, "dev"], cwd=game, env=env, stdout=output, stderr=subprocess.STDOUT)
        try:
            wait(starts, "--rom" if sys.platform == "darwin" else "-B")
            first = int(starts.read_text().split()[0])
            room = game / "assets/rooms/start.json"
            original = json.loads(room.read_text())
            room.write_text("{}")
            wait(log, "Build failed")
            os.kill(first, 0)
            if len(starts.read_text().splitlines()) != 1:
                raise ValueError("a failed build replaced the player")
            original["rows"][1] = "17" + original["rows"][1][2:]
            room.write_text(json.dumps(original))
            wait(starts, "\n", 2)
            if (game / "assets/cells.bin").read_bytes()[21] != 7:
                raise ValueError("map edit did not reach the cartridge")
            write_capture(game / "assets/player.png", np.zeros((8, 8), dtype=np.uint8))
            wait(starts, "\n", 3)
            if (game / "assets/tiles.bin").read_bytes()[32:48] != bytes([255] * 16):
                raise ValueError("player edit was ignored")
            with (game / "src/game.rs").open("a") as source:
                source.write("\n// Rebuild from a Rust edit.\n")
            wait(starts, "\n", 4)
        finally:
            proc.terminate()
            proc.wait(timeout=10)
    for line in starts.read_text().splitlines():
        try:
            os.kill(int(line.split()[0]), 0)
        except ProcessLookupError:
            continue
        raise ValueError("dev left a player running")


def verify_editor(game):
    import urllib.error
    import urllib.request

    proc = subprocess.Popen([RGB, "edit", "--no-open"], cwd=game, env=ENV, stdout=subprocess.PIPE, text=True)
    try:
        origin, token = proc.stdout.readline().strip().split("/#")
        def request(body=None, *, key=token, site=origin, status=200):
            headers = {"Content-Type": "application/json", "X-RGB": key, "Origin": site}
            data = None if body is None else json.dumps(body).encode()
            req = urllib.request.Request(origin + "/rooms", data=data, headers=headers)
            try:
                with urllib.request.urlopen(req, timeout=5) as response:
                    assert response.status == status
                    return json.load(response)
            except urllib.error.HTTPError as err:
                assert err.code == status, err.read()
        request(key="bad", status=403)
        doc = request()["rooms"][0]
        request(doc, site="https://invalid.example", status=403)
        request(dict(doc, name="../hall"), status=400)
        doc["room"]["objects"]["hero"] = [0, 0]
        request(doc, status=400)
        doc["room"]["objects"]["hero"] = [8, 9]
        rows = doc["room"]["rows"]
        rows[1] = "17" + rows[1][2:]
        request(doc)
        request(doc, status=409)
    finally:
        proc.terminate()
        proc.wait(timeout=10)
    scenario = game / "tests/edited.json"
    scenario.write_text('[{"frames":4,"expect":{"player_x":64,"player_y":72}}]')
    call(game, "test", scenario)
    assert (game / "assets/cells.bin").read_bytes()[21] == 7


def verify_dungeon(game, capture):
    if not capture["state"]["won"]:
        raise ValueError("vault did not open")
    # This state is correct but the image is intentionally the wrong room.
    wrong = game / "tests/wrong.json"
    wrong.write_text('[{"frames":4,"expect":{"room_id":0},"expect_screenshot":"vault"}]')
    golden = game / "tests/golden/vault.png"
    before = golden.read_bytes()
    call(game, "test", wrong, failure="pixels differ")
    folder = game / "target/tests/wrong"
    failure = read_inspection((folder / "failure.png").read_bytes())
    if (not (folder / "diff.png").is_file() or failure["state"]["room_id"] != 0
            or golden.read_bytes() != before):
        raise ValueError("wrong screenshot evidence or reference was overwritten")
    wrong.write_text('[{"frames":4,"expect":{"room_id":1}}]')
    call(game, "test", wrong, failure="room_id expected 1")
    if (folder / "diff.png").exists() or not (folder / "failure.png").exists():
        raise ValueError("state failure retained a stale image difference")
    wrong.write_text('[{"frames":4,"expect_screenshot":"hall"}]')
    call(game, "test", wrong)
    if any(folder.glob("*.png")):
        raise ValueError("a passing run retained stale screenshots")
    wrong.write_text('[{"frames":4,"expect_screenshot":"../outside"}]')
    call(game, "test", wrong, failure="invalid reference")
    wrong.write_text('[{"frames":4,"expect_screenshot":"missing"}]')
    call(game, "test", wrong, failure="cannot read tests/golden/missing.png")
    small = game / "tests/golden/small.png"
    small.write_bytes((game / "assets/sprites.png").read_bytes())
    wrong.write_text('[{"frames":4,"expect_screenshot":"small"}]')
    call(game, "test", wrong, failure="expected a static 160x144 PNG")
    # Split a continuous press while inspection is suspended for the first load.
    route = json.loads((game / "tests/smoke.json").read_text())
    wrong.write_text(json.dumps(route[:3] + [{"frames": 132, "buttons": ["left"]},
                                             dict(route[3], frames=15)]))
    call(game, "test", wrong)
    objects = game / "assets/objects.bin"
    positions = objects.read_bytes()
    for name, role in [("hall", "hero"), ("crypt", "bat"), ("crypt", "key"), ("vault", "chest")]:
        path = game / "assets/rooms" / (name + ".json")
        original = path.read_bytes()
        doc = json.loads(original)
        doc["objects"]["renamed"] = doc["objects"].pop(role)
        path.write_text(json.dumps(doc))
        call(game, "build", failure="object names")
        assert objects.read_bytes() == positions
        path.write_bytes(original)
    verify_editor(game)
    world = game / "assets/world.json"
    cells = game / "assets/cells.bin"
    before = cells.read_bytes()
    for invalid in ('["hall","hall"]', '["hall","Hall"]', '["../escape"]', '["missing"]'):
        world.write_text(invalid)
        call(game, "build", failure="room")
        if cells.read_bytes() != before:
            raise ValueError("bad world modified the compiled map")


def verify(tmp):
    for name, screenshot in (("top-down", "open"), ("blank", "left"), ("platformer", "jump"), ("dungeon", "win"),
                             ("relay", "dock"), ("relay-rules", "dock")):
        slug = "pressure-plate" if name == "top-down" else name
        game = tmp / (name + " game")
        call(tmp, "new", game, "--template", name, "--name", slug)
        call(game, "build")
        cartridge = game / f"target/cartridge/{slug}.gb"
        digest = sha256(cartridge.read_bytes()).hexdigest()
        if digest not in call(game, "load", "--dry-run"):
            raise ValueError("incorrect offline preview")
        if name == "top-down":
            expected = json.loads((ROOT / "docs/journal/V09/plate.json").read_bytes())["production"]
            if digest != expected["rom_sha256"]:
                raise ValueError("starter differs from the production oracle")
        call(game, "test")
        folder = game / "target/tests/smoke"
        capture = read_inspection((folder / f"{screenshot}.png").read_bytes())
        if capture["rom_sha256"] != sha256((game / f"target/inspection/{slug}.gb").read_bytes()).hexdigest():
            raise ValueError("screenshot does not describe the test cartridge")
        if name in ("relay", "relay-rules"):
            from test_studio import exercise
            exercise(game, RGB, ENV)
        if name == "dungeon":
            if len(sys.argv) == 3:
                subprocess.run([sys.executable, "-B", ROOT / "tools/pocket/test-dungeon.py",
                                game, sys.argv[2], slug], cwd=ROOT, check=True, timeout=180)
            verify_saves(game, slug)
            verify_player(game, slug)
            verify_dungeon(game, capture)
        if name == "blank":
            bad = game / "tests/bad.json"
            bad.write_text('[{"frames":4,"expect":{"player_x":false}}]')
            call(game, "test", bad, failure="player_x expected False")
            if not read_inspection((game / "target/tests/bad/failure.png").read_bytes()):
                raise ValueError("missing failure evidence")
            bad.write_text('[{"frames":4,"expect":{"player_x":10}}]')
            call(game, "test", bad)
            if (game / "target/tests/bad/failure.png").exists():
                raise ValueError("successful test retained stale failure evidence")
            bad.write_text('[{"frames":4,"screenshot":"../escape","expect":{"player_x":10}}]')
            call(game, "test", bad, failure="screenshot name")
            reload_game(game)
        if sha256(cartridge.read_bytes()).hexdigest() != digest:
            raise ValueError("preview or test replaced the production ROM")
        print(f"Verified {name} {digest}", flush=True)


if __name__ == "__main__":
    with TemporaryDirectory() as work:
        verify(Path(work).resolve())
