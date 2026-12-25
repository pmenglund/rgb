"""Replay the same completed-picture inputs on both Ember Vault ROMs in RGB Pocket."""
# SPDX-License-Identifier: MIT
from hashlib import sha256
import io
import json
from pathlib import Path
import subprocess
import sys

# Lock, key, return, approach the chest facing right, open, restart.
ROUTE = [(1, 96), (2, 382), (0, 4), (1, 400), (0, 4), (2, 48),
         (1, 16), (0, 4), (16, 6), (0, 6), (128, 22), (0, 6)]


def replay(binary, game, build, goldens, slug):
    rom = game / "target" / build / f"{slug}.gb"
    identity = sha256(rom.read_bytes()).hexdigest()
    # Frame 1 is startup, frame 2 is the first hall picture.
    masks = [0, 0] + [mask for mask, duration in ROUTE for _ in range(duration)]
    stream = io.BytesIO(subprocess.run(
        [binary, rom], input=b"".join(b"%d\n" % m for m in masks),
        stdout=subprocess.PIPE, check=True, timeout=60).stdout)
    digest = sha256()
    checks = {2: "hall", 98: "locked", 968: "win", 996: "hall"}
    # HUD, west door, chest position and east door distinguish the three maps.
    maps = {484: (11, 3, 4, 9), 680: (11, 9, 4, 9), 884: (19, 9, 12, 2)}
    transitions = []
    previous = 0
    for i, mask in enumerate(masks, 1):
        header = json.loads(stream.readline())
        cells, rgb = stream.read(360), stream.read(69120)
        if (len(rgb) != 69120 or header["frame"] != i or header["buttons"] != mask
                or header["rom_sha256"] != identity):
            raise ValueError(f"{build} frame {i} has a bad header or image")
        if i in checks and rgb != goldens[checks[i]]:
            raise ValueError(f"{build} frame {i} differs from {checks[i]}")
        if i in maps and (cells[37], cells[181], cells[194], cells[198]) != maps[i]:
            raise ValueError(f"{build} frame {i} has the wrong inventory or map")
        elapsed = header["cycle"] - previous
        if i > 2:
            digest.update(rgb)
            if elapsed > 70224:
                transitions.append(dict(frame=i, cycles=elapsed))
        previous = header["cycle"]
    if stream.read(1) or len(transitions) != 4:
        raise ValueError("unexpected frame count or room changes")
    return dict(rom_sha256=identity, checked=checks, map_checks=maps, transitions=transitions,
                pictures_after_boot=len(masks) - 2, rgb_sha256=digest.hexdigest())


if __name__ == "__main__":
    game, binary = map(Path, sys.argv[1:3])
    slug = sys.argv[3] if len(sys.argv) > 3 else "ember-vault"
    goldens = {key: subprocess.check_output(
        ["sh", "tools/rom-tool", "inspect", "--pixels", game / f"tests/golden/{key}.png"])
        for key in ("hall", "locked", "win")}
    runs = {build: replay(binary, game, build, goldens, slug) for build in ("cartridge", "inspection")}
    if runs["cartridge"]["rgb_sha256"] != runs["inspection"]["rgb_sha256"]:
        raise ValueError("inspection changed the displayed route")
    print(json.dumps(runs, indent=2))
