"""Measure fixed ROM, static WRAM and child launches on the two native builds."""
import hashlib
import json
from pathlib import Path
import runpy
import sys

TOOLS = Path(__file__).resolve().parent
BENCH = runpy.run_path(str(TOOLS / "benchmark-extended.py"))
COUNTS = (0, 1, 4, 5, 16, 64)


def measure(kind, target, llvm):
    symbols, memory = BENCH["layout"](llvm, target / "rgb-native-rom.elf")
    rom = (target / "rgb-native-rom.gb").read_bytes()
    report = dict(rust_rom_sha256=hashlib.sha256(rom).hexdigest(), memory=memory,
                  initializer_bytes=symbols["l__INITIALIZER"])
    if kind == "native":
        BENCH["require"]("_NATIVE_PROGRAM" in symbols, "expected the traced native image")
        return report
    BENCH["require"](kind == "launches", "unknown memory probe")
    assemble = runpy.run_path(str(TOOLS / "test-core-parity.py"))["assemble"]
    rows = []
    for count in COUNTS:
        # Read back the argument at the top of the child stack, or the
        # original word for a zero-argument launch. At one this is V11's case.
        # Only the last argument carries the sentinel. Earlier arguments
        # read zero from global 1 so a misplaced final word is observable.
        args = "0100 " * (count - 1) + "0000 " if count else ""
        source = (f"14 1234 0000 0e {count:02x} 0006 @child 00 {args}00 "
                  f"child: 13 {'ffff' if count else '0000'} 0007 00")
        code = assemble(source, symbols["_PROGRAM"])
        row = BENCH["repeat"](lambda marker: BENCH["rust_pass"](
            rom, symbols, memory["static_end"], code, marker))
        BENCH["require"](row["global_7"] == 0x1234, f"incorrect child readback for {count} arguments")
        rows.append(dict(arguments=count, **row))
    return dict(report, launches=rows)


if __name__ == "__main__":
    kind, target, llvm = sys.argv[1:]
    print(json.dumps(measure(kind, Path(target), Path(llvm)), indent=2))
