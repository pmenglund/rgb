"""Replay directional input and observe real SM83 VRAM writes and DMG frames."""
import argparse
import hashlib
import json
import runpy
import struct
import zlib
from pathlib import Path

import numpy as np
from pyboy import PyBoy

boot = runpy.run_path(str(Path(__file__).with_name("test-boot-rom.py")))
ROW = 0x9900
# Disassembled _rgb_write_cell: LD C,A / LD B,$99 / LD A,E / LD (BC),A / RET.
CELL_WRITER = bytes.fromhex("4f06997b02c9")


def expected_pixels(column):
    image = np.full((144, 160), 255, dtype=np.uint8)
    image[64:72, 8 * column:8 * (column + 1)] = 0
    return image


def write_capture(path, pixels):
    # Encode the emulator's grayscale pixels losslessly without a GUI dependency.
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    scanlines = b"".join(b"\x00" + row.tobytes() for row in pixels)
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 160, 144, 8, 0, 0, 0, 0))
                     + chunk(b"IDAT", zlib.compress(scanlines)) + chunk(b"IEND", b""))


def replay(path, capture):
    boot["check_emulator"]()
    rom = path.read_bytes()
    boot["check_header"](rom, b"RGB T02", 0)
    if rom.count(CELL_WRITER) != 1:
        raise ValueError("expected one reviewed gameplay VRAM store")
    pc = rom.index(CELL_WRITER) + 4
    events = []
    frames = []
    with path.open("rb") as stream:
        gb = PyBoy(stream, window="null", cgb=False, sound_emulated=False,
                   color_palette=(0xffffff, 0xaaaaaa, 0x555555, 0), log_level="ERROR")
        try:
            gb.set_emulation_speed(0)
            def observe(_):
                regs = gb.register_file
                events.append({"address": regs.B << 8 | regs.C, "value": regs.A,
                               "ly": gb.memory[0xff44], "mode": gb.memory[0xff41] & 3})
            gb.hook_register(0, pc, observe, None)
            for frame in range(1, 181):
                gb.tick(1, True, False)
                if gb.memory[ROW + 9] == 1 and np.array_equal(gb.screen.ndarray[:, :, 0], expected_pixels(9)):
                    break
            else:
                raise ValueError("initial tile was not rendered")
            if events:
                raise ValueError("unexpected gameplay writes before input")
            column = 9
            def step(action, expected):
                nonlocal column
                if action:
                    command, button = action.split()
                    if command == "press":
                        gb.button_press(button)
                    else:
                        gb.button_release(button)
                events.clear()
                gb.tick(1, True, False)
                wanted = [] if column == expected else [(ROW + column, 0), (ROW + expected, 1)]
                if [(e["address"], e["value"]) for e in events] != wanted:
                    raise ValueError(f"unexpected tile writes on {action or 'hold'}: {events}, expected {wanted}")
                if any(e["mode"] != 1 or not 144 <= e["ly"] <= 153 for e in events):
                    raise ValueError("gameplay tile write outside VBlank")
                if list(gb.memory[ROW:ROW + 32]) != [int(i == expected) for i in range(32)]:
                    raise ValueError("tile map failed readback")
                # The completed scanout precedes this tick's VBlank writes.
                pixels = gb.screen.ndarray[:, :, :3]
                if not np.all(pixels == expected_pixels(column)[:, :, None]):
                    raise ValueError("rendered pixels differ from the expected column")
                frames.append({"input": action or "hold", "visible_column": column, "map_column": expected,
                               "pixel_sha256": hashlib.sha256(pixels.tobytes()).hexdigest(), "writes": list(events)})
                if capture and len(frames) == 2:
                    write_capture(capture, pixels[:, :, 0])
                column = expected
            for action, expected in [("press right", 10), ("", 10), ("", 10), ("release right", 10),
                                     ("press left", 9), ("", 9), ("release left", 9),
                                     ("press a", 9), ("release a", 9)]:
                step(action, expected)
            for direction, path_columns in [("left", [*range(8, -1, -1), 0]),
                                            ("right", [*range(1, 20), 19])]:
                for target in path_columns:
                    step("press " + direction, target)
                    step("release " + direction, target)
        finally:
            gb.stop(save=False)
    return {"rom_sha256": hashlib.sha256(rom).hexdigest(), "rom_bytes": len(rom),
            "emulator": "PyBoy DMG", "initial_image_frame": frame, "store_pc": pc, "frames": frames}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rom", type=Path)
    parser.add_argument("report", type=Path)
    parser.add_argument("--capture", type=Path)
    args = parser.parse_args()
    args.report.write_text(json.dumps(replay(args.rom, args.capture), indent=2) + "\n")
