#!/bin/sh
# Build the playable Rust ROM; its buttons require no test harness.
set -eu
output=${1:-target/p01/rust}
sh tools/check-target-toolchain.sh
RGB_ROM_TOOL=$(sh tools/rom-tool --path)
export RGB_ROM_TOOL
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
trap 'exit 1' HUP INT TERM
llvm=${RGB_LLVM_BIN:-$(rustc --print sysroot)/../llvm/bin}
if [ "$#" -ge 2 ]; then
    workspace=$2
else
    workspace=$scratch
    sh tools/prepare-target-workspace.sh demo-rom "$workspace"
fi
(cd "$workspace/examples/demo-rom" && CARGO_NET_OFFLINE=true CARGO_TARGET_DIR="$workspace/target" cargo gb build)
cmp "$workspace/Cargo.lock" examples/demo-rom/Cargo.lock
"$RGB_ROM_TOOL" demo "$workspace/examples/demo-rom/target" "$llvm" "$output"
echo "$output/lantern-room.gb"
