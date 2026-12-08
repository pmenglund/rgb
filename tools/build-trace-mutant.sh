#!/bin/sh
# Build a deliberately faulty reference consumer in a disposable workspace.
set -eu
dest=${1:?supply an output directory for the test executable}
mkdir -p "$dest"
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
trap 'exit 1' HUP INT TERM
cp Cargo.toml Cargo.lock "$scratch/"
cp -R crates "$scratch/"
python3 - "$scratch/crates/rgb-vm/src/lib.rs" <<'PY'
from pathlib import Path
import sys
p = Path(sys.argv[1])
source = p.read_text()
store = "self.globals[usize::from(index)] = value,"
if source.count(store) != 1:
    raise SystemExit("global store mutation no longer identifies one statement")
p.write_text(source.replace(store, "{ let _ = (index, value); },"))
PY
(cd "$scratch" && CARGO_TARGET_DIR="$scratch/target" cargo build --bin rgb-trace --locked --offline)
cp "$scratch/target/debug/rgb-trace" "$dest/rgb-trace-mutant"
