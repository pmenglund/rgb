"""Extract the V02 observation symbols and memory regions from its linked ELF."""
import argparse
import json
import subprocess
from pathlib import Path

NAMES = ("_STACK_SCRIPT", "_INPUT_SCRIPT", "_V02_STATE", "_V02_CASE", "_V02_RECORD",
         "_V02_EVENTS", "_V02_PROBE", "_v02_publish", "_rgb_dmg_store_video", "_rgb_vm_commit_word")


def layout(llvm, elf):
    definitions = subprocess.check_output([llvm / "llvm-nm", "-n", "--defined-only", elf], text=True)
    symbols = {}
    for line in definitions.splitlines():
        fields = line.split()
        if len(fields) == 3 and fields[2] in NAMES:
            name = fields[2]
            if name in symbols:
                raise ValueError(f"duplicate {name}")
            symbols[name] = int(fields[0], 16)
    if symbols.keys() != set(NAMES):
        raise ValueError("missing cartridge observation symbols")
    sizes = subprocess.check_output([llvm / "llvm-size", "-A", elf], text=True)
    regions = {}
    for line in sizes.splitlines():
        fields = line.split()
        if len(fields) == 3 and fields[1].isdigit() and fields[2].isdigit():
            name, size, start = fields
            regions[name] = {"start": int(start), "size": int(size)}
    static_end = max(regions[s]["start"] + regions[s]["size"] for s in (".data", ".bss"))
    if not 0xc000 < static_end < 0xe000:
        raise ValueError("static data outside expected WRAM")
    return {"symbols": symbols, "sections": regions, "static_end": static_end, "stack_top": 0xe000}


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("llvm", type=Path)
    parser.add_argument("elf", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.write_text(json.dumps(layout(args.llvm, args.elf), indent=2, sort_keys=True) + "\n")
