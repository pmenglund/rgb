"""Boot the T01 ROM and exchange two challenge bytes with the SM83 program."""

import hashlib
import json
import sys
from importlib.metadata import distribution
from pathlib import Path

import pyboy
from pyboy import PyBoy


def check_header(rom, title=b"RGB T01", cgb_flag=0x80):
    if len(rom) != 32768:
        raise ValueError("expected a 32 KiB ROM")
    # Compare the boot header without embedding the vendor image in RGB.
    if hashlib.sha256(rom[0x104:0x134]).hexdigest() != "daf4cabdc852baa0291849203f0b41fd0b4ecd58e0d7aff4a509f5de4d7f9a2e":
        raise ValueError("bad cartridge boot logo")
    if rom[0x134:0x143].rstrip(b"\0") != title or rom[0x143] != cgb_flag:
        raise ValueError("unexpected cartridge title or CGB flag")
    if rom[0x147:0x14A] != bytes(3):
        raise ValueError("expected a flat cartridge with 32 KiB ROM and no SRAM")
    checksum = -(sum(rom[0x134:0x14D]) + 0x19) & 0xFF
    if rom[0x14D] != checksum:
        raise ValueError("bad cartridge header checksum")
    global_checksum = (sum(rom[:0x14E]) + sum(rom[0x150:])) & 0xFFFF
    if int.from_bytes(rom[0x14E:0x150], "big") != global_checksum:
        raise ValueError("bad cartridge global checksum")


def check_emulator():
    lock = json.loads((Path(__file__).resolve().parents[1] / "reference/rust-target.json").read_text())
    package = distribution("pyboy")
    if package.version != lock["emulator"]["version"] or not Path(pyboy.__file__).resolve().is_relative_to(
        Path(package.locate_file("pyboy")).resolve()
    ):
        raise ValueError("expected the pinned PyBoy installation")


def verify(path):
    check_emulator()
    rom = path.read_bytes()
    check_header(rom)
    with path.open("rb") as stream:
        machine = PyBoy(stream, window="null", sound_emulated=False, cgb=True)
        try:
            machine.set_emulation_speed(0)
            for frame in range(1, 181):
                machine.tick(1, False, False)
                if machine.memory[0xC102] == 0x51:
                    break
            else:
                raise ValueError("cartridge did not signal ready in 180 frames")
            replies = []
            for challenge in (0x12, 0x6B):
                machine.memory[0xC100] = challenge
                machine.tick(1, False, False)
                reply = machine.memory[0xC101]
                if reply != challenge ^ 0xA5:
                    raise ValueError(f"bad reply {reply:#04x} to challenge {challenge:#04x}")
                replies.append(reply)
        finally:
            machine.stop(save=False)
    return {"sha256": hashlib.sha256(rom).hexdigest(), "boot_frame": frame, "replies": replies}


if __name__ == "__main__":
    print(json.dumps(verify(Path(sys.argv[1])), sort_keys=True))
