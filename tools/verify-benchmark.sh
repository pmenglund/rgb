#!/bin/sh
set -eu
python=${RGB_EMULATOR_PYTHON:-python3}
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
trap 'exit 1' HUP INT TERM
build=${RGB_BENCHMARK_DIR:-$scratch/build}
if [ -z "${RGB_BENCHMARK_DIR:-}" ]; then
    sh tools/verify-reference.sh --build-benchmark "$build"
fi
for run in first repeat; do
    "$python" tools/benchmark-reference.py "$build" "$scratch/$run.json"
done
cmp "$scratch/first.json" "$scratch/repeat.json"
if ! cmp -s "$scratch/first.json" docs/journal/B01/linux.json &&
   ! cmp -s "$scratch/first.json" docs/journal/B01/macos.json; then
    echo "C benchmark differed from both reviewed reports." >&2
    cat "$scratch/first.json" >&2
    exit 1
fi
echo "All four scheduler workloads reproduced the reviewed C baseline."
