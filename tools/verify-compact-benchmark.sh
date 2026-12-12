#!/bin/sh
set -eu
python=${RGB_EMULATOR_PYTHON:-python3}
evidence=${RGB_EVIDENCE_DIR:-target/compact-benchmark}
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
trap 'exit 1' HUP INT TERM
sh tools/check-target-toolchain.sh
c=${RGB_BENCHMARK_DIR:-$scratch/c}
if [ -z "${RGB_BENCHMARK_DIR:-}" ]; then
    sh tools/verify-reference.sh --build-benchmark "$c"
fi
mkdir -p "$evidence"
sh tools/build-benchmark.sh "$scratch/bench"
build="$scratch/bench/examples/bench-rom/target"
"$python" tools/benchmark-compact.py "$c" "$build" "$evidence/compact.json" \
    --check docs/journal/V10/compact.json
