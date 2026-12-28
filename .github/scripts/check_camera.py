# SPDX-License-Identifier: MIT
"""Compare every displayed Crossroads pixel with a flat world, outside the SDK.

Run with RGB's PyBoy environment, from a built camera starter. An optional
second argument writes silent 160×144 gray frames for a local recording.
"""
import hashlib
import io
import json
from pathlib import Path
import sys

import numpy as np
from pyboy import PyBoy


def check(rom, recording=None):
    # Reconstruct the complete picture from the authored sections, without
    # using the camera code, VRAM, scroll registers or inspection values.
    rooms = []
    for name in ("grove", "pond", "meadow", "orchard"):
        rows = json.loads(Path(f"assets/rooms/{name}.json").read_text())["rows"]
        rooms.append(np.array([[int(c, 32) for c in row] for row in rows]))
    world = np.block([rooms[:2], rooms[2:]])
    world[1:-1, 19:21] = 4
    world[17:19, 1:-1] = 4
    bits = np.unpackbits(np.fromfile("assets/tiles.bin", dtype=np.uint8)).reshape(-1, 8, 2, 8)
    art = 255 - 85 * (bits[:, :, 0] + 2 * bits[:, :, 1])
    background = art[world].transpose(0, 2, 1, 3).reshape(288, 320)
    # Render the authored pixels directly, independently of the tile packer,
    # its mirrored copies, or how the game positions individual hardware sprites.
    actor = json.loads(Path("assets/metasprite.json").read_text())
    w, h = actor["width"], actor["height"]
    bx, by, bw, bh = actor["hitbox"]
    poses = [255 - 85 * np.array(list(frame), dtype=np.uint8).reshape(h, w)
             for frame in actor["frames"]]
    image = rom.read_bytes()
    gb = PyBoy(io.BytesIO(image), window="null", cgb=False, sound_emulated=False,
               log_level="ERROR", color_palette=(0xffffff, 0xaaaaaa, 0x555555, 0))
    trace = hashlib.sha256()
    try:
        gb.tick(200, True)
        inputs = [set(step.get("buttons", []))
                  for step in json.loads(Path("tests/smoke.json").read_text())
                  for _ in range(step["frames"])]
        inputs.extend([{"up"}] * 132)  # Return from the south wall to the center.
        # Reverse at every sub-tile phase, including the walking animation change.
        for length in range(1, 17):
            inputs.extend([{"down", "right"}] * length + [{"up", "left"}] * length)
        inputs.extend([set()] * 4)
        x, y, stride, left = 160-w//2, 144-h//2, 0, False
        previous = set()
        for i, keys in enumerate(inputs):
            for b in sorted(previous - keys):
                gb.button_release(b)
            for b in sorted(keys - previous):
                gb.button_press(b)
            previous = keys
            gb.tick(1, True)
            # Sampled at VBlank, applied on the next update, then scanned out.
            move = inputs[i - 2] if i >= 2 else set()
            dx = ("right" in move) - ("left" in move)
            dy = ("down" in move) - ("up" in move)
            old = x, y
            for a, b in ((dx, 0), (0, dy)):
                px, py = x + a + bx, y + b + by
                if x+a < 0 or y+b < 0 or px+bw > 320 or py+bh > 288:
                    continue
                cells = world[py//8:(py+bh-1)//8+1, px//8:(px+bw-1)//8+1]
                if not ((cells == 1) | (cells == 7)).any():
                    x, y = x+a, y+b
            stride = stride + 1 if old != (x, y) else 0
            if stride and dx:
                left = dx < 0
            u, v = min(160, max(0, x+w//2-80)), min(144, max(0, y+h//2-72))
            expected = background[v:v+144, u:u+160].copy()
            player = poses[(stride // actor["ticks"]) % len(poses)]
            if left:
                player = player[:, ::-1]
            sx, sy = x-u, y-v
            patch = expected[max(0, sy):sy+h, max(0, sx):sx+w]
            ox, oy = max(0, -sx), max(0, -sy)
            shown = player[oy:oy+patch.shape[0], ox:ox+patch.shape[1]]
            patch[shown != 255] = shown[shown != 255]
            actual = gb.screen.ndarray[:, :, 0]
            if not np.array_equal(expected, actual):
                row, col = np.argwhere(actual != expected)[0]
                raise ValueError(f"frame {i+1} at ({col},{row}), player {x},{y}, camera {u},{v}")
            trace.update(actual.tobytes())
            if recording:
                recording.write(actual.tobytes())
        return dict(rom_sha256=hashlib.sha256(image).hexdigest(), frames=len(inputs),
                    pixels_per_frame=160*144, gray_sha256=trace.hexdigest())
    finally:
        gb.stop(save=False)


if __name__ == "__main__":
    if len(sys.argv) == 3:
        with open(sys.argv[2], "xb") as output:
            report = check(Path(sys.argv[1]), output)
    else:
        report = check(Path(sys.argv[1]))
    print(json.dumps(report, indent=2))
