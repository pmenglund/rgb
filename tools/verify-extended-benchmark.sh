#!/bin/sh
set -eu
python=${RGB_EMULATOR_PYTHON:-python3}
llvm=${RGB_LLVM_BIN:-$(rustc --print sysroot)/../llvm/bin}
out=${RGB_EVIDENCE_DIR:-target/extended-benchmark}
sh tools/check-target-toolchain.sh
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
trap 'exit 1' HUP INT TERM
c=${RGB_BENCHMARK_DIR:-$scratch/c}
if [ -z "${RGB_BENCHMARK_DIR:-}" ]; then
    sh tools/verify-reference.sh --build-benchmark "$c"
fi
mkdir -p "$out"
sh tools/build-extended-benchmark.sh "$scratch/bench"
target="$scratch/bench/examples/native-rom/target"
"$python" tools/benchmark-extended.py "$c" "$target" "$llvm" "$out/extended.json"
"$python" tools/native-memory.py launches "$target" "$llvm" > "$scratch/launches-memory.json"
cmp "$scratch/launches-memory.json" "docs/journal/$(cat reference/extended-revision)/launches-memory.json"
cp "$scratch/launches-memory.json" "$out/"
