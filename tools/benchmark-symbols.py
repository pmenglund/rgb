"""Extract linked addresses from the pinned SM83 ELF."""
import json
import subprocess
import sys
from pathlib import Path

llvm, elf, dest = map(Path, sys.argv[1:])
names = subprocess.check_output([llvm/"llvm-nm", "-n", "--defined-only", elf], text=True)
needed = {"_STOP","_COPY","_STACK","_INPUT","_B02_STATE","_B02_CASE","_B02_RESULT",
          "_B02_GLOBAL","_main","_b02_pass","_b02_clock"}
symbols = {v[2]: int(v[0], 16) for row in names.splitlines()
           if len(v := row.split()) == 3 and v[2] in needed}
if set(symbols) != needed:
    raise ValueError("missing benchmark symbol")
sizes = subprocess.check_output([llvm/"llvm-size", "-A", elf], text=True)
symbols["static_end"] = max(int(v[1])+int(v[2]) for row in sizes.splitlines()
                            if len(v := row.split()) == 3 and v[0] in (".data", ".bss"))
dest.write_text(json.dumps(symbols, indent=2, sort_keys=True) + "\n")
