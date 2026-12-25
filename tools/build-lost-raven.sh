#!/bin/sh
# Call from the repository root with the pinned T01 compiler and cargo-gb.
set -eu
sh tools/check-target-toolchain.sh
out="$PWD/target/lost-raven"
mkdir -p "$out"
llvm=${RGB_LLVM_BIN:-$(rustc --print sysroot)/../llvm/bin}
cd examples/lost-raven-rom
rustc --edition=2021 export.rs -o "$out/export"
cp Cargo.lock "$out/expected.lock"
CARGO_NET_OFFLINE=true cargo gb build
cmp "$out/expected.lock" Cargo.lock
"${RGB_BUILD_PYTHON:-python3}" -B pack.py "$out" "$llvm"
