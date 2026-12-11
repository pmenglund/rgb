#!/bin/sh
# Build the unmodified B02 harness and its matching symbol map.
set -eu
dir=${1:?provide an absolute scratch directory}
llvm=${RGB_LLVM_BIN:-$(rustc --print sysroot)/../llvm/bin}
sh tools/prepare-target-workspace.sh bench-rom "$dir"
(cd "$dir/examples/bench-rom" && CARGO_NET_OFFLINE=true CARGO_TARGET_DIR="$dir/target" cargo gb build)
cmp "$dir/Cargo.lock" examples/bench-rom/Cargo.lock
build="$dir/examples/bench-rom/target"
python3 tools/benchmark-symbols.py "$llvm" "$build/rgb-bench-rom.elf" "$build/symbols.json"
