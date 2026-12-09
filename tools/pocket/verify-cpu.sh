#!/bin/sh
set -eu
: "${RGB_SM83_VECTORS:?set RGB_SM83_VECTORS to the pinned SingleStepTests/sm83 checkout}"
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
python3 -B tools/pocket/cpu-vectors.py "$RGB_SM83_VECTORS/v1" > "$scratch/cases"
RGB_CPU_CASES="$scratch/cases" cargo test --release --locked --offline -p rgb-emulator \
    --lib vectors::single_step -- --exact --ignored --nocapture > "$scratch/report" || {
    cat "$scratch/report" >&2
    exit 1
}
grep -F "498000 register, memory and T-cycle comparisons passed" "$scratch/report"
