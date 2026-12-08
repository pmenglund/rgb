#!/bin/sh
# Requires the pinned rust-z80 rustc and cargo-gb on PATH, plus a populated
# Cargo cache. See docs/journal/T01/plan.md for tool preparation.
set -eu

root=$(pwd -P)
fixture="$root/examples/boot-rom"
python=${RGB_EMULATOR_PYTHON:-python3}
compiler=$(rustc -vV)
expected=$(jq -er .rust.commit reference/rust-target.json)
if ! printf '%s\n' "$compiler" | grep -Fx "commit-hash: $expected" >/dev/null; then
    echo "verify-target requires the pinned rust-z80 compiler $expected on PATH" >&2
    exit 1
fi
host=$(printf '%s\n' "$compiler" | sed -n 's/^host: //p')
sysroot=$(rustc --print sysroot)
manifest="$sysroot/rgb-toolchain.json"
jq -en --slurpfile lock reference/rust-target.json --slurpfile build "$manifest" \
    '$build[0].rust == $lock[0].rust.commit and $build[0].llvm == $lock[0].llvm.commit' >/dev/null
(cd "$sysroot" && jq -er '.checksums' "$manifest" | shasum -a 256 -c -)
packager=$(command -v cargo-gb)
install_root=$(cd "$(dirname "$packager")/.." && pwd -P)
revision=$(jq -er .rust_gb.commit reference/rust-target.json)
jq -e --arg suffix "#$revision)" \
    '.installs | to_entries | any((.key | startswith("cargo-gb ") and endswith($suffix)) and (.value.bins | index("cargo-gb") != null))' \
    "$install_root/.crates2.json" >/dev/null
digest=$(jq -er --arg host "$host" '.verified_boot_rom[$host]' reference/rust-target.json) || {
    echo "No reviewed ROM digest for $host. Build the fixture directly to measure a candidate." >&2
    exit 1
}
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
trap 'exit 1' HUP INT TERM

# cargo-gb places the packaged ROM under the working crate even when Cargo
# uses a separate target directory. Give each build fresh sources and outputs.
for build in first second; do
    dir="$scratch/$build"
    mkdir -p "$dir"
    cp -R "$fixture/src" "$fixture/Cargo.toml" "$fixture/Cargo.lock" "$fixture/header.toml" "$dir/"
    (cd "$dir" && CARGO_NET_OFFLINE=true CARGO_TARGET_DIR="$dir/target" cargo gb build)
    cmp "$dir/Cargo.lock" "$fixture/Cargo.lock"
done

cmp "$scratch/first/target/rgb-boot.gbc" "$scratch/second/target/rgb-boot.gbc"
(cd "$scratch/first/target" && printf '%s  rgb-boot.gbc\n' "$digest" | shasum -a 256 -c -)
"$python" "$root/tools/test-boot-rom.py" "$scratch/first/target/rgb-boot.gbc"

# Prove the behavioral oracle rejects a valid cartridge with faulty Rust logic.
dir="$scratch/second"
sed 's/\^ 0xa5/^ 0x5a/' "$fixture/src/lib.rs" > "$dir/src/lib.rs"
(cd "$dir" && CARGO_NET_OFFLINE=true CARGO_TARGET_DIR="$dir/target" cargo gb build)
if "$python" "$root/tools/test-boot-rom.py" "$dir/target/rgb-boot.gbc" > "$scratch/rejection" 2>&1; then
    echo "Emulator accepted the incorrect challenge reply." >&2
    exit 1
fi
grep -F 'bad reply 0x48 to challenge 0x12' "$scratch/rejection"

cp "$scratch/first/target/rgb-boot.gbc" "$scratch/bad-header.gbc"
printf 'X' | dd of="$scratch/bad-header.gbc" bs=1 seek=308 conv=notrunc 2>/dev/null
if "$python" "$root/tools/test-boot-rom.py" "$scratch/bad-header.gbc" > "$scratch/rejection" 2>&1; then
    echo "Header verifier accepted a damaged title." >&2
    exit 1
fi
grep -F 'unexpected cartridge title or CGB flag' "$scratch/rejection"
