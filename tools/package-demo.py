"""Package the flat Rust game in the pilot's eight-bank MBC5 cartridge."""
import hashlib
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

source, llvm, output = map(Path, sys.argv[1:])
rom = bytearray((source / "lantern-room.gb").read_bytes())
if len(rom) != 32768 or rom[0x147:0x14a] != bytes([0x19, 0, 0]) or rom[0x14d] != -(sum(rom[0x134:0x14d]) + 25) & 255:
    raise ValueError("unexpected cargo-gb cartridge layout")
rom.extend(b"\xff" * (131072 - len(rom)))
rom[0x148] = 2
rom[0x14d] = -(sum(rom[0x134:0x14d]) + 25) & 255
rom[0x14e:0x150] = ((sum(rom[:0x14e]) + sum(rom[0x150:])) & 65535).to_bytes(2, "big")
elf = source / "lantern-room.elf"
names = subprocess.check_output([llvm / "llvm-nm", "-n", "--defined-only", elf], text=True)
symbols = {f[2]: int(f[0], 16) for line in names.splitlines() if len(f := line.split()) == 3 and f[2] in ("_ROOM_STATE", "_ROOM_SCRIPT")}
if "_ROOM_SCRIPT" not in symbols or ("_ROOM_STATE" in symbols) != (os.getenv("RGB_REPLAY_STATE") == "1"):
    raise ValueError("unexpected room symbols for the requested build")
sizes = subprocess.check_output([llvm / "llvm-size", "-A", elf], text=True)
sections = {f[0]: [int(f[2]),int(f[1])] for line in sizes.splitlines()
            if len(f := line.split()) == 3 and f[1].isdigit() and f[2].isdigit()}
layout = {"state": symbols.get("_ROOM_STATE"), "script": symbols["_ROOM_SCRIPT"], "sections": sections,
          "rom_sha256": hashlib.sha256(rom).hexdigest()}
output.mkdir(parents=True, exist_ok=True)
(output / "lantern-room.gb").write_bytes(rom)
shutil.copyfile(elf, output / "lantern-room.elf")
(output / "layout.json").write_text(json.dumps(layout, indent=2, sort_keys=True) + "\n")
