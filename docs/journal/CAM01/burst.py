# SPDX-License-Identifier: MIT
"""Check a full batch, then teleport to the far corner. Run in the probe game."""
import hashlib
import io
import json
from pathlib import Path
import sys

import numpy as np
from pyboy import PyBoy


def check(image):
    bits = np.unpackbits(np.fromfile("assets/tiles.bin", dtype=np.uint8)).reshape(-1, 8, 2, 8)
    art = 255 - 85 * (bits[:, :, 0] + 2 * bits[:, :, 1])
    index = np.arange(83 * 75).reshape(75, 83)
    corner = ((index ^ (index >> 5)) & 7)[-18:, -20:]
    expected = art[corner].transpose(0, 2, 1, 3).reshape(144, 160)
    gb = PyBoy(io.BytesIO(image), window="null", cgb=False, sound_emulated=False,
               log_level="ERROR", color_palette=(0xffffff, 0xaaaaaa, 0x555555, 0))
    try:
        gb.tick(200, True)
        previous = gb.memory[0x9800]
        for frame in range(512):
            gb.tick(1, True)
            row = bytes(gb.memory[0x9800:0x9810])
            if row != bytes([previous ^ 1]) * 16:
                raise ValueError((frame, previous, row))
            if not np.array_equal(gb.screen.ndarray[:8, :128, 0], np.tile(art[previous], (1, 16))):
                raise ValueError(f"split picture on frame {frame}")
            previous = row[0]
        gb.button_press("a")
        gb.tick(160, True)
        if (gb.memory[0xff43], gb.memory[0xff42]) != (504 % 256, 456 % 256):
            raise ValueError("wrong scroll registers after teleport")
        if not np.array_equal(gb.screen.ndarray[:, :, 0], expected):
            raise ValueError("wrong picture after teleport")
        return dict(rom_sha256=hashlib.sha256(image).hexdigest(), frames=512, writes=16,
                    origin=[504, 456], pixels_after_teleport=expected.size)
    finally:
        gb.stop(save=False)


if __name__ == "__main__":
    print(json.dumps(check(Path(sys.argv[1]).read_bytes())))
