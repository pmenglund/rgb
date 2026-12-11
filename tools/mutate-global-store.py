"""Deliberately drop the global store in a disposable rgb-vm source copy."""
from pathlib import Path
import sys
p = Path(sys.argv[1])
source = p.read_text()
equal = sys.argv[2:] == ["equal"]
if p.name == "fixed.rs":
    store = "commit_word(slot, value);"
    expected = 2  # INPUT_GET and SET / SET_CONST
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
p.write_text(source.replace(store, replacement))
