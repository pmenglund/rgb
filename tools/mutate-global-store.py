"""Deliberately drop the global store in a disposable rgb-vm source copy."""
from pathlib import Path
import sys
p = Path(sys.argv[1])
source = p.read_text()
fault = sys.argv[2] if len(sys.argv) > 2 else "all"
sites = {"equal-input": "0x54", "equal-set": "0x13", "equal-const": "0x14"}
equal = fault == "equal" or fault in sites
if p.name == "fixed.rs":
    store = "commit_word(slot, value);"
    expected = 3  # INPUT_GET, SET_CONST and SET
    keep = "index < 0 || *slot != value" if equal else "index < 0"
    replacement = "if " + keep + " { " + store + " }"
else:
    store = "commit_word(&mut self.globals[usize::from(index)], value),"
    expected = 1
    replacement = "{ let _ = (index, value); },"
    if equal:
        replacement = "if self.globals[usize::from(index)] != value { " + store.rstrip(",") + "; },"
if source.count(store) != expected:
    raise SystemExit(f"global store mutation expected {expected} sites in {p.name}")
if fault in sites:
    # Match the decoder arm, never the fallback for truncated operands.
    start = source.index(f"({sites[fault]}, [_,")
    end = source.index("\n                }", start)
    position = source.index(store, start, end)
    source = source[:position] + replacement + source[position + len(store):]
elif fault in ("all", "equal"):
    source = source.replace(store, replacement)
else:
    raise SystemExit(f"unknown store mutation: {fault}")
p.write_text(source)
