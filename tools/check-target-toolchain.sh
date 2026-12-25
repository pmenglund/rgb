#!/bin/sh
# Verify the pinned SM83 compiler, linker and Cargo packager from the checkout or game root.
set -eu
for tool in cargo rustc jq shasum; do
    command -v "$tool" >/dev/null || { echo "Missing $tool. Run rgb setup and rgb doctor." >&2; exit 1; }
done
compiler=$(rustc -vV)
expected=$(jq -er .rust.commit reference/rust-target.json)
if ! printf '%s\n' "$compiler" | grep -Fx "commit-hash: $expected" >/dev/null; then
    echo "Expected rust-z80 $expected on PATH. Run rgb setup and rgb doctor." >&2
    exit 1
fi
sysroot=$(rustc --print sysroot)
manifest="$sysroot/rgb-toolchain.json"
jq -en --slurpfile lock reference/rust-target.json --slurpfile build "$manifest" \
    '$build[0].rust == $lock[0].rust.commit and $build[0].llvm == $lock[0].llvm.commit' >/dev/null || {
    echo "Expected the pinned Rust and LLVM revisions in $manifest. Run rgb doctor." >&2
    exit 1
}
(cd "$sysroot" && jq -ej '.checksums' "$manifest" | shasum -a 256 -c - >/dev/null) || {
    echo "Compiler checksum failure in $sysroot. Check the installation with rgb doctor." >&2
    exit 1
}
packager=$(command -v cargo-gb) || { echo "Missing cargo-gb. Run rgb setup." >&2; exit 1; }
install_root=$(cd "$(dirname "$packager")/.." && pwd -P)
revision=$(jq -er .rust_gb.commit reference/rust-target.json)
jq -e --arg suffix "#$revision)" \
    '.installs | to_entries | any((.key | startswith("cargo-gb ") and endswith($suffix)) and (.value.bins | index("cargo-gb") != null))' \
    "$install_root/.crates2.json" >/dev/null || {
    echo "Expected cargo-gb at revision $revision. Check $packager with rgb doctor." >&2
    exit 1
}
