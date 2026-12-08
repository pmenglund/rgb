#!/bin/sh
# Preserve JSON results, including the first divergence, in the evidence directory.
set -eu
python=${RGB_EMULATOR_PYTHON:-python3}
evidence=${RGB_EVIDENCE_DIR:-target/q01}
mkdir -p "$evidence"
build=${RGB_ORACLE_DIR:-$evidence/oracle}
if [ -z "${RGB_ORACLE_DIR:-}" ]; then
    sh tools/verify-reference.sh --build-oracle "$build"
fi
binary=${RGB_TRACE_BINARY:-${CARGO_TARGET_DIR:-target}/debug/rgb-trace}
if [ -z "${RGB_TRACE_BINARY:-}" ]; then
    cargo build --bin rgb-trace --locked --offline
fi
mutant=${RGB_MUTANT_BINARY:-$evidence/rgb-trace-mutant}
if [ -z "${RGB_MUTANT_BINARY:-}" ]; then
    sh tools/build-trace-mutant.sh "$evidence"
fi
"$python" tools/test-generated-cases.py
for run in first repeat; do
    "$python" tools/generated-parity.py "$build" "$binary" --result "$evidence/$run.json"
done
cmp "$evidence/first.json" "$evidence/repeat.json"
if ! cmp -s "$evidence/first.json" docs/journal/Q01/seeded-results.json &&
   ! cmp -s "$evidence/first.json" docs/journal/Q01/mac-build-results.json; then
    echo "Seed corpus differs from both reviewed build reports: $evidence/first.json" >&2
    exit 1
fi
fixture=compatibility/regressions/dropped-global.json
"$python" tools/generated-parity.py "$build" "$binary" --case "$fixture" --result "$evidence/regression.json"
# An unexpected failure must not be confused with an observed semantic difference.
faultdir=$(mktemp -d "$evidence/fault.XXXXXXXX")
if "$python" tools/generated-parity.py "$build" "$mutant" --count 1 --result "$faultdir/report.json"; then
    echo "Faulty runtime passed parity checks." >&2
    exit 1
fi
if "$python" tools/generated-parity.py "$build" "$mutant" --case "$fixture" --result "$faultdir/regression.json"; then
    echo "Faulty runtime accepted the saved regression." >&2
    exit 1
fi
"$python" - "$evidence/first.json" "$faultdir/report.json" "$fixture" "$faultdir/regression.json" <<'PY'
import json
import sys
from pathlib import Path
summary, report, regression, direct = [json.loads(Path(path).read_text()) for path in sys.argv[1:]]
if set(summary["opcodes"]) != set("00 01 02 09 13 14 18 27 54".split()):
    raise SystemExit("seed suite missed an implemented opcode")
if set(summary["scheduler_results"]) != {"busy", "idle", "done", "exception"}:
    raise SystemExit("seed suite missed a scheduler result")
fault = report["failure"]
if fault["difference"]["field"] != "globals_changed" or fault["minimal_case"] != regression:
    raise SystemExit("fault did not reproduce the recorded first-difference class and regression")
for difference in (fault["minimal_difference"], direct["failure"]["difference"]):
    if (difference["field"], difference["opcode"]) != ("globals_changed", 2):
        raise SystemExit("minimized mutant replay did not reproduce the same field and opcode")
print("Caught the dropped global store and reproduced the minimized regression")
PY
"$python" tools/test-core-parity.py "$build" "$binary" "$evidence/core.json"
"$python" tools/gbvm-coverage.py --require-complete --core "$evidence/core.json" > "$evidence/coverage.json"
cmp "$evidence/coverage.json" docs/journal/V03/coverage.json
