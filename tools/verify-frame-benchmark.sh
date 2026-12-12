#!/bin/sh
set -eu
python=${RGB_EMULATOR_PYTHON:-python3}
out=${RGB_EVIDENCE_DIR:-target/frame-benchmark}
llvm=${RGB_LLVM_BIN:-$(rustc --print sysroot)/../llvm/bin}
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
trap 'exit 1' HUP INT TERM
mkdir -p "$out"
RGB_REPLAY_STATE=0 sh tools/build-demo.sh "$scratch/room"
sh tools/build-pressure-plate.sh "$scratch/plate"
"$python" tools/benchmark-frames.py "$llvm" "$scratch/room/lantern-room.elf" \
    "$scratch/plate/pressure-plate.elf" "$out/frames.json"
cmp "$out/frames.json" "docs/journal/$(cat reference/vm-revision)/frames.json"
echo "Production frame timings and ordered video writes reproduced."
