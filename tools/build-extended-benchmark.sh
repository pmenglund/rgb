#!/bin/sh
# Use the native cartridge's lock, linker and release options, omitting its trace driver.
set -eu
dir=${1:?provide an absolute scratch directory}
sh tools/prepare-target-workspace.sh native-rom "$dir"
cp examples/native-rom/benchmark.rs "$dir/examples/native-rom/src/lib.rs"
(cd "$dir/examples/native-rom" && CARGO_NET_OFFLINE=true CARGO_TARGET_DIR="$dir/target" cargo gb build)
cmp "$dir/Cargo.lock" examples/native-rom/Cargo.lock
