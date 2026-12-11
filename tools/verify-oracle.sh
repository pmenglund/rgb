#!/bin/sh
# Run from the repository root, optionally with a prebuilt, pinned oracle.
set -eu
python=${RGB_EMULATOR_PYTHON:-python3}
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
trap 'exit 1' HUP INT TERM
build=${RGB_ORACLE_DIR:-$scratch/build}
if [ -z "${RGB_ORACLE_DIR:-}" ]; then
    sh tools/verify-reference.sh --build-oracle "$build"
fi
for fixture in compatibility/fixtures/*.json; do
    "$python" tools/trace-oracle.py "$build" "$fixture" --check > "$scratch/first"
    "$python" tools/trace-oracle.py "$build" "$fixture" --check > "$scratch/second"
    cmp "$scratch/first" "$scratch/second"
    printf 'Replayed %s twice\n' "$fixture"
done
# Reproduce the separate V08 physical-store trace on either reviewed C build.
"$python" - > "$scratch/assignments.json" <<'PYASSIGN'
import json
from pathlib import Path
ref = json.loads(Path("docs/journal/V08/equal-assignments.json").read_text())
ref["id"] = ref["fixture"]
ref["expected"] = [{k: v for k, v in event.items() if k != "emulator_frame"}
                   for event in ref.pop("events")]
print(json.dumps(ref))
PYASSIGN
"$python" tools/trace-oracle.py "$build" "$scratch/assignments.json" --check > "$scratch/assignment-trace.json"
echo "Replayed equal-value SET_CONST and SET stores."
# Change only the instruction operand. The expected observations stay intact.
"$python" - "$scratch/fault.json" <<'PYFAULT'
import json
import sys
from pathlib import Path
fixture = json.loads(Path("compatibility/fixtures/stack-and-wait.json").read_text())
program = bytearray.fromhex(fixture["bytecode"])
program[2] ^= 1
fixture["bytecode"] = program.hex()
Path(sys.argv[1]).write_text(json.dumps(fixture))
PYFAULT
if "$python" tools/trace-oracle.py "$build" "$scratch/fault.json" --check > "$scratch/error" 2>&1; then
    echo 'Oracle accepted the fault.' >&2
    exit 1
fi
grep -F "event 0, writes: expected [['stack', 0, 52], ['stack', 1, 18]], observed [['stack', 0, 53], ['stack', 1, 18]]" "$scratch/error"
