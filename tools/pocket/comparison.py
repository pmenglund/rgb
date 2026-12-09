"""Shared in-memory DMG and CGB comparison. No path, save file or dashboard access."""
from hashlib import sha256
from importlib.metadata import version
import io
import json
import subprocess


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def compare(probe, rom, case, descriptor=None):
    require(sha256(rom).hexdigest() == case["sha256"], "cartridge digest differs")
    require(version("pyboy") == "2.9.0", "expected PyBoy 2.9.0")
    from pyboy import PyBoy

    masks = case["inputs"] if "inputs" in case else [0] * case["frames"]
    skip = case["pyboy_boot_ticks"]
    addresses = case.get("addresses", [])
    require(1 <= len(masks) <= 3600 and all(type(v) is int and 0 <= v <= 255 for v in masks),
            "invalid input masks")
    require(type(skip) is int and 0 <= skip <= 3600, "invalid startup interval")
    require(len(addresses) <= 32 and all(type(a) is int and 0 <= a <= 65535 for a in addresses),
            "invalid checkpoint addresses")
    cgb = case.get("system", "DMG") == "CGB"
    require(len(rom) >= 0x150 and (rom[0x143] & 0xc0 == 0xc0) == cgb, "cartridge system differs")
    request = json.dumps(dict(rom_bytes=len(rom), addresses=addresses, descriptor=descriptor)).encode()
    result = subprocess.run([probe], input=request + b"\n" + rom + bytes(masks),
                            capture_output=True, timeout=120)
    require(result.returncode == 0, "Pocket could not run this case")
    pocket = [json.loads(line) for line in result.stdout.splitlines()]
    require(len(pocket) == len(masks), "incomplete Pocket trace")
    reference = []
    gb = PyBoy(io.BytesIO(rom), window="null", cgb=cgb, sound_emulated=False, log_level="ERROR",
               color_palette=(0xffffff, 0xaaaaaa, 0x555555, 0))
    try:
        gb.set_emulation_speed(0)
        if skip:
            gb.tick(skip, False)
        previous = 0
        for i, mask in enumerate(masks, 1):
            for bit, button in enumerate(("right", "left", "up", "down", "a", "b", "select", "start")):
                if (mask ^ previous) & (1 << bit):
                    (gb.button_press if mask & (1 << bit) else gb.button_release)(button)
            previous = mask
            require(gb.tick(1, True), "reference stopped")
            r = gb.register_file
            rgb = gb.screen.ndarray[:, :, :3]
            if cgb:
                # PyBoy exposes the high five bits. Expand them by replication
                # to match cgb-acid2's published 8-bit representation.
                rgb = (rgb & 248) | (rgb >> 5)
            reference.append(dict(tick=skip+i, pc=r.PC, registers=[r.B*256+r.C, r.D*256+r.E, r.HL],
                                  bytes=[gb.memory[a] for a in addresses],
                                  rgb=sha256(rgb.tobytes()).hexdigest()))
    finally:
        gb.stop(save=False)
    return pocket, reference
