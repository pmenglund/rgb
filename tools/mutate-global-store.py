"""Deliberately drop the global store in a disposable rgb-vm source copy."""
from pathlib import Path
import sys
p = Path(sys.argv[1])
source = p.read_text()
store = "commit_word(&mut self.globals[usize::from(index)], value),"
if source.count(store) != 1:
    raise SystemExit("global store mutation no longer identifies one statement")
replacement = "{ let _ = (index, value); },"
if sys.argv[2:] == ["equal"]:
    replacement = "if self.globals[usize::from(index)] != value { " + store.rstrip(",") + "; },"
p.write_text(source.replace(store, replacement))
