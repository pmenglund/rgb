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

ROOT = Path(__file__).resolve().parents[1]
RGB = Path(sys.argv[1]).resolve() if len(sys.argv) == 2 else ROOT / "tools/rgb"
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


def verify(tmp):
    for name, screenshot in (("top-down", "open"), ("blank", "left"), ("platformer", "jump")):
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
