#!/bin/sh
# Verify the pinned SM83 compiler, linker and Cargo packager from the repo root.
set -eu
compiler=$(rustc -vV)
expected=$(jq -er .rust.commit reference/rust-target.json)
if ! printf '%s\n' "$compiler" | grep -Fx "commit-hash: $expected" >/dev/null; then
    echo "Expected rust-z80 $expected on PATH. See docs/journal/T01/BUILD.md for setup." >&2
    exit 1
fi
host=$(printf '%s\n' "$compiler" | sed -n 's/^host: //p')
sysroot=$(rustc --print sysroot)
manifest="$sysroot/rgb-toolchain.json"
jq -en --slurpfile lock reference/rust-target.json --slurpfile build "$manifest" \
    '$build[0].rust == $lock[0].rust.commit and $build[0].llvm == $lock[0].llvm.commit' >/dev/null
(cd "$sysroot" && jq -ej '.checksums' "$manifest" | shasum -a 256 -c -)
packager=$(command -v cargo-gb)
install_root=$(cd "$(dirname "$packager")/.." && pwd -P)
revision=$(jq -er .rust_gb.commit reference/rust-target.json)
jq -e --arg suffix "#$revision)" \
    '.installs | to_entries | any((.key | startswith("cargo-gb ") and endswith($suffix)) and (.value.bins | index("cargo-gb") != null))' \
    "$install_root/.crates2.json" >/dev/null
