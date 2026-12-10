#!/bin/sh
# Always prepare a fresh packager and Cargo cache in the disposable target container.
set -eu
src=/bootstrap/rust-z80
pin=reference/rust-target.json
cargo install --locked --root /tools/packager --git "$(jq -er .rust_gb.repository "$pin")" \
    --rev "$(jq -er .rust_gb.commit "$pin")" cargo-gb
for game in demo-rom pressure-plate-rom; do
    cargo fetch --locked --manifest-path "examples/$game/Cargo.toml"
done

case ${1:-build} in
    dependencies) exit 0 ;;
    build) ;;
    *) exit 2 ;;
esac

mkdir "$src"
git init -q "$src"
git -C "$src" fetch --depth=1 "$(jq -er .rust.repository "$pin")" "$(jq -er .rust.commit "$pin")"
git -C "$src" checkout --detach FETCH_HEAD
git -C "$src" submodule update --init --depth=1 src/llvm-project src/tools/cargo library/backtrace
# Keep compiler dependencies and the source tree out of the offline job.
jobs=$(nproc)
if [ "$jobs" -gt 8 ]; then jobs=8; fi
CARGO_HOME=/bootstrap/cargo RGB_BUILD_JOBS="$jobs" sh tools/build-sm83-toolchain.sh "$src"
python3 -B tools/pocket/export_toolchain.py "$src" /tools/rust-z80
