"""Play Lantern Room using physical input and compare full frames with the room specification."""
import argparse
import hashlib
import json
import re
import runpy
from pathlib import Path

import numpy as np
from pyboy import PyBoy

ROOT = Path(__file__).resolve().parents[1]
INPUT = runpy.run_path(str(ROOT / "tools/test-input-rom.py"))
BUTTONS = ("right", "left", "up", "down", "a", "b", "select", "start")
SPEC = json.loads((ROOT / "demo/room.json").read_text())


def background(state):
    cells = np.array([[SPEC["legend"][char] for char in row] for row in SPEC["map"]], dtype=np.uint8)
    _, x, y, _, light, _ = state
    lamp_x, lamp_y = SPEC["lantern"]
    cells[lamp_y, lamp_x] = 3 + light
    cells[y, x] = 2
    return cells


def picture(cells):
    patterns = np.array([[[255 - 85 * int(shade) for shade in row] for row in tile]
                         for tile in SPEC["tiles"]], dtype=np.uint8)
    return patterns[cells].transpose(0, 2, 1, 3).reshape(144, 160)


def c_layout(directory):
    names = re.findall(r"^\s*([0-9a-fA-F]{8})\s+(_room_(?:state|script))\s", (directory / "rom.map").read_text(), re.M)
    symbols = {name: int(address, 16) for address, name in names}
    if len(names) != len(symbols) or "_room_script" not in symbols:
        raise ValueError("C linker map lacks unique room symbols")
    return {"state": symbols.get("_room_state"), "script": symbols["_room_script"]}


def replay(rom_path, layout, capture=None, production=False, observer=None):
    rom = rom_path.read_bytes()
    script = bytes.fromhex(SPEC["script"])
    origin = layout["script"]
    if not 0 <= origin <= 0x4000 - len(script) or rom[origin:origin + len(script)] != script:
        raise ValueError("linked lantern script differs from the canonical bytecode")
    if len(rom) != 131072 or rom[0x148] != 2 or rom[0x147] not in (0x19, 0x1b):
        raise ValueError("expected an eight-bank MBC5 cartridge")
    if (layout["state"] is None) != production:
        raise ValueError("unexpected telemetry for build role")
    if not production and not 0xc000 <= layout["state"] <= 0xdff8:
        raise ValueError("room state outside WRAM")
    if rom[0x14d] != (-(sum(rom[0x134:0x14d]) + 25) & 255) or int.from_bytes(rom[0x14e:0x150], "big") != (sum(rom[:0x14e]) + sum(rom[0x150:])) & 65535:
        raise ValueError("invalid cartridge checksums")
    initial = [0, *SPEC["player"], 0, 0, 0]
    normal = [initial, initial, *SPEC["replay"]]
    masks = [s[0] for s in SPEC["replay"]] + [0, 0]
    last = SPEC["replay"][-1]
    normal += [[0, last[1], last[2], 0, last[4], 0]] * 2
    initial_pixels = picture(background(initial))[:, :, None]
    frames = []
    lit_captured = False
    with rom_path.open("rb") as stream:
        gb = PyBoy(stream, window="null", sound_emulated=False, cgb=False,
                   color_palette=(0xffffff, 0xaaaaaa, 0x555555, 0), log_level="ERROR")
        gb.set_emulation_speed(0)
        state_ptr = layout["state"]
        interrupts = []
        try:
            gb.hook_register(0, 0x40, lambda _: interrupts.append(gb.memory[0xff44]), None)
            for boot_frame in range(1, 361):
                gb.tick(1, True, False)
                ready = (np.all(gb.screen.ndarray[:, :, :3] == initial_pixels) if production
                         else gb.memory[state_ptr + 7] == 0xa7)
                if ready:
                    break
            else:
                raise ValueError("game did not reach the room")
            gb.tick(2, True, False)
            base = None if production else gb.memory[state_ptr + 6]
            if observer:
                observer.arm(gb)
            pad = 0
            for i, new_pad in enumerate(masks):
                for bit, name in enumerate(BUTTONS):
                    if (pad ^ new_pad) & (1 << bit):
                        (gb.button_press if new_pad & (1 << bit) else gb.button_release)(name)
                pad = new_pad
                interrupts.clear()
                if observer:
                    observer.begin(gb)
                gb.tick(1, True, False)
                if observer:
                    observer.end(gb)
                if len(interrupts) != 1 or not 144 <= interrupts[0] <= 153:
                    raise ValueError(f"frame {i}: expected one physical VBlank interrupt, got {interrupts}")
                # Input sampled in VBlank affects the following update. Its
                # map change appears in the next completed scanout.
                expected = normal[i + 1]
                state = None
                if not production:
                    observed = list(gb.memory[state_ptr:state_ptr + 8])
                    x, y, blocked, light, active, sample, frame, ready = observed
                    state = [sample, x, y, blocked, light, active]
                    if state != expected or ready != 0xa7 or frame != (base + i + 1) % 256:
                        raise ValueError(f"game state differs on frame {i}: got {state}, expected {expected}")
                mapped = background(expected)
                actual = np.array([gb.memory[0x9800 + 32*y:0x9800 + 32*y + 20] for y in range(18)], dtype=np.uint8)
                if not np.array_equal(actual, mapped):
                    raise ValueError(f"visible tile map differs on frame {i}")
                pixels = gb.screen.ndarray[:, :, :3]
                if not np.all(pixels == picture(background(normal[i]))[:, :, None]):
                    raise ValueError(f"rendered pixels differ on frame {i}")
                if normal[i][4] == 2 and not lit_captured:
                    if capture:
                        INPUT["write_capture"](capture, pixels[:, :, 0])
                    lit_captured = True
                frames.append({"frame": i, "pad": pad, "state": state, "vblank_interrupts": len(interrupts),
                               "map_sha256": hashlib.sha256(actual.tobytes()).hexdigest(),
                               "pixels_sha256": hashlib.sha256(pixels.tobytes()).hexdigest()})
            if observer:
                observer.finish(gb)
            if not lit_captured:
                raise ValueError("replay did not display the completed event")
        finally:
            gb.stop(save=False)
    return {"boot_frame": boot_frame, "rom_sha256": hashlib.sha256(rom).hexdigest(), "frames": frames}


def check_held_start(path, state_ptr):
    """Observe the first two game updates with Right held throughout boot."""
    with path.open("rb") as stream:
        gb = PyBoy(stream, window="null", sound_emulated=False, cgb=False, log_level="ERROR")
        gb.set_emulation_speed(0)
        try:
            gb.button_press("right")
            for _ in range(360):
                gb.tick(1, False, False)
                if gb.memory[state_ptr + 7] == 0xa7:
                    break
            else:
                raise ValueError("boot-held game did not reach the room")
            for frame, pad, distance in [(1, 0, 0), (2, 1, 1), (3, 1, 1)]:
                x, y = SPEC["player"]
                state = list(gb.memory[state_ptr:state_ptr + 8])
                if state != [x + distance, y, 0, 0, 0, pad, frame, 0xa7]:
                    raise ValueError(f"held startup input differs on update {frame}: {state}")
                gb.tick(1, False, False)
        finally:
            gb.stop(save=False)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("c_build", type=Path)
    parser.add_argument("rust_build", type=Path)
    parser.add_argument("report", type=Path)
    parser.add_argument("--capture", type=Path)
    parser.add_argument("--production", action="store_true")
    args = parser.parse_args()
    INPUT["boot"]["check_emulator"]()
    c_path = args.c_build / "rom.gb"
    rust_path = args.rust_build / "lantern-room.gb"
    c_symbols = c_layout(args.c_build)
    rust_symbols = json.loads((args.rust_build / "layout.json").read_text())
    c = replay(c_path, c_symbols, production=args.production)
    rust = replay(rust_path, rust_symbols, args.capture, args.production)
    if not args.production:
        check_held_start(c_path, c_symbols["state"])
        check_held_start(rust_path, rust_symbols["state"])
    if c["frames"] != rust["frames"]:
        raise ValueError("C and Rust replays differ")
    frames = c.pop("frames")
    rust.pop("frames")
    args.report.write_text(json.dumps({"c": c, "rust": rust, "frames": frames}, indent=2) + "\n")
