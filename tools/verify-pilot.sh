#!/bin/sh
# Run from the repository root with the pinned target compiler first on PATH.
set -eu
export RGB_PILOT_FULL_RESET=1
output=${RGB_EVIDENCE_DIR:-target/i01}
python=${RGB_EMULATOR_PYTHON:-python3}
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
trap 'exit 1' HUP INT TERM
mkdir -p "$output" "$scratch/reports"
if [ -z "${RGB_ARCHIVE_DIR:-}" ]; then
    sh tools/verify-reference.sh --fetch-only "$scratch/inputs"
    export RGB_ARCHIVE_DIR="$scratch/inputs"
fi
if [ -z "${RGB_ORACLE_DIR:-}" ]; then
    sh tools/verify-reference.sh --build-oracle "$scratch/oracle"
    export RGB_ORACLE_DIR="$scratch/oracle"
fi
if [ -z "${RGB_GAME_C_DIR:-}" ]; then
    sh tools/verify-reference.sh --build-game "$scratch/game-c"
    export RGB_GAME_C_DIR="$scratch/game-c"
fi
# Host Cargo and its Rust compiler normally share a bin directory.
host_bin=${RGB_HOST_BIN:-$(dirname "$(command -v cargo)")}
(PATH="$host_bin:$PATH"; export PATH CARGO_TARGET_DIR="$scratch/host" RGB_EVIDENCE_DIR="$scratch/generated"
 cargo xtask verify verify-generated)
sh tools/verify-oracle.sh
sh tools/verify-benchmark.sh
source="$RGB_ARCHIVE_DIR/gbvm-$(jq -r .gbvm.commit reference/lock.json).tar.gz"
python3 tools/inventory.py "$source" --oracle-dir "$RGB_ORACLE_DIR"
python3 tools/test-inventory.py "$source"
RGB_EVIDENCE_DIR="$scratch/input" sh tools/verify-input.sh
RGB_EVIDENCE_DIR="$scratch/vm" sh tools/verify-target-vm.sh
RGB_EVIDENCE_DIR="$scratch/demo" sh tools/verify-demo.sh
RGB_EVIDENCE_DIR="$scratch/performance" sh tools/verify-viability.sh
python3 tools/pilot-dashboard.py "$scratch/reports"
python3 tools/pilot-effort.py "$scratch/reports"
journal=docs/journal/I01
for name in dashboard.json DASHBOARD.md effort.json EFFORT.md; do cmp "$scratch/reports/$name" "$journal/$name"; done
"$python" tools/capture-pilot.py "$scratch/demo/rust" "$scratch/media"
cmp "$scratch/media/replay.png" "$journal/replay.png"
cmp "$scratch/media/frames.json" "$journal/frames.json"
python3 tools/package-pilot.py "$scratch/demo/rust" "$scratch/media" "$output/pilot.zip"
