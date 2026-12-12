"""Play the production pressure-plate ROM with D-pad input and inspect its display."""
import hashlib
import json
from pathlib import Path
import runpy
import sys

import numpy as np
from pyboy import PyBoy

TOOLS = Path(__file__).resolve().parent
INPUT = runpy.run_path(str(TOOLS / "test-input-rom.py"))
ROOM = json.loads((TOOLS.parent / "demo/room.json").read_text())
PLATE = (7, 9)
DOOR = (9, 8)
# button, expected player position, expected latch, checkpoint
ROUTE = [
    ("right", (7, 8), False, "approach"),
    ("right", (8, 8), False, "beside-door"),
    ("right", (8, 8), False, "closed-door-blocks"),
    ("left",  (7, 8), False, "turn-back"),
    ("down",  (7, 9), True,  "plate-opens-door"),
    ("up",    (7, 8), True,  "leave-plate"),
    ("right", (8, 8), True,  "return-to-door"),
    ("right", (9, 8), True,  "cross-door"),
    ("right", (10, 8), True, "through-door"),
    ("up",    (10, 7), True, "beside-wall"),
    ("left",  (10, 7), True, "wall-still-blocks"),
    ("right", (11, 7), True, "east-aisle-1"),
    ("right", (12, 7), True, "east-aisle-2"),
    ("right", (13, 7), True, "east-aisle-3"),
    ("right", (14, 7), True, "turn-north"),
    ("up",    (14, 6), True, "north-aisle-1"),
    ("up",    (14, 5), True, "north-aisle-2"),
    ("up",    (14, 4), True, "beside-pillar"),
    ("right", (14, 4), True, "pillar-blocks"),
]


def observe(gb, player, opened, label, plate):
    expected = np.array([[ROOM["legend"][ch] for ch in row] for row in ROOM["map"]], dtype=np.uint8)
    expected[:, DOOR[0]] = 1
    expected[DOOR[1], DOOR[0]] = 9 if opened else 8
    expected[plate[1], plate[0]] = 11 if opened else 10
    expected[player[1], player[0]] = 2
    cells = np.array([gb.memory[0x9800 + y*32:0x9800 + y*32 + 20] for y in range(18)])
    if not np.array_equal(cells, expected):
        raise ValueError(f"{label}: visible map differs from the expected game state")

    # Independently decode both Game Boy bitplanes and compare completed screen pixels.
    raw = np.array(gb.memory[0x8000:0x80c0], dtype=np.uint8).reshape(12, 8, 2)
    if len({tile.tobytes() for tile in raw}) != 12:
        raise ValueError("door and plate states require distinct artwork")
    bits = np.unpackbits(raw[..., None], axis=3)
    tiles = 255 - 85 * (bits[:, :, 0] + 2 * bits[:, :, 1])
    picture = tiles[expected].transpose(0, 2, 1, 3).reshape(144, 160)
    if not np.all(gb.screen.ndarray[:, :, :3] == picture[:, :, None]):
        raise ValueError(f"{label}: displayed pixels differ")
    return dict(checkpoint=label, player=player, door_open=opened,
                screen_sha256=hashlib.sha256(picture.tobytes()).hexdigest())


def replay(rom, output, *, plate=PLATE, route=ROUTE, observer=None):
    INPUT["boot"]["check_emulator"]()
    data = rom.read_bytes()
    INPUT["boot"]["check_header"](data, b"PRESSURE PLATE", 0)
    output.mkdir(parents=True, exist_ok=True)
    with rom.open("rb") as stream:
        gb = PyBoy(stream, window="null", cgb=False, sound_emulated=False,
                   color_palette=(0xffffff, 0xaaaaaa, 0x555555, 0), log_level="ERROR")
        try:
            gb.set_emulation_speed(0)
            for boot in range(1, 361):
                gb.tick(1, True, False)
                if gb.memory[0xff40] == 0x91 and gb.memory[0x9800 + 8*32 + 9] == 8:
                    break
            else:
                raise ValueError("cartridge did not display the closed door")
            gb.tick(3, True, False)
            checks = [observe(gb, (6, 8), False, "start", plate)]
            if observer:
                observer.arm(gb)

            def advance(count):
                for _ in range(count):
                    if observer:
                        observer.begin(gb)
                    gb.tick(1, True, False)
                    if observer:
                        observer.end(gb)

            for button, player, opened, label in route:
                gb.button_press(button)
                advance(5)  # A held direction gives one move.
                checks.append(observe(gb, player, opened, label, plate))
                gb.button_release(button)
                advance(3)
                observe(gb, player, opened, label, plate)
                if label == "through-door":
                    INPUT["write_capture"](output / "through-door.png", gb.screen.ndarray[:, :, 0])
            if observer:
                observer.finish(gb)
        finally:
            gb.stop(save=False)
    report = dict(rom_sha256=hashlib.sha256(data).hexdigest(), boot_frame=boot,
                  checks=checks, directions=[entry[0] for entry in route])
    (output / "replay.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    replay(Path(sys.argv[1]), Path(sys.argv[2]))
