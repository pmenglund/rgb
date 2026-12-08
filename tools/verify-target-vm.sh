#!/bin/sh
set -eu
root=$(pwd -P)
python=${RGB_EMULATOR_PYTHON:-python3}
llvm=${RGB_LLVM_BIN:-$(rustc --print sysroot)/../llvm/bin}
evidence=${RGB_EVIDENCE_DIR:-target/v02}
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
trap 'exit 1' HUP INT TERM
mkdir -p "$evidence"
# The T01 check binds the pinned compiler, linker, packager and emulator to a known ROM.
sh tools/verify-target.sh
build() {
    dir=$1
    (cd "$dir/examples/vm-rom" && CARGO_NET_OFFLINE=true CARGO_TARGET_DIR="$dir/target" cargo gb build)
    cmp "$dir/Cargo.lock" "$root/examples/vm-rom/Cargo.lock"
    target="$dir/examples/vm-rom/target"
    python3 tools/vm-rom-layout.py "$llvm" "$target/rgb-vm-rom.elf" "$dir/layout.json"
}
for run in first second; do
    dir="$scratch/$run"
    mkdir -p "$dir/examples/vm-rom" "$dir/crates"
    cp -R crates/rgb-hal crates/rgb-vm crates/rgb-target "$dir/crates/"
    cp -R examples/vm-rom/src examples/vm-rom/header.toml "$dir/examples/vm-rom/"
    # Cargo hashes out-of-workspace path dependencies by absolute path. Put
    # all four packages in one workspace so equivalent checkouts link alike.
    sed '/^\[workspace\]/,$d' examples/vm-rom/Cargo.toml > "$dir/examples/vm-rom/Cargo.toml"
    cat > "$dir/Cargo.toml" <<'TOML'
[workspace]
resolver = "2"
members = ["crates/*", "examples/vm-rom"]
TOML
    sed -n '/^\[profile.release\]/,$p' examples/vm-rom/Cargo.toml >> "$dir/Cargo.toml"
    cp examples/vm-rom/Cargo.lock "$dir/Cargo.lock"
    build "$dir"
    "$python" tools/test-target-vm.py "$target/rgb-vm-rom.gb" "$dir/layout.json" "$dir/report.json"
    cmp "$dir/report.json" docs/journal/V02/target-traces.json
    cmp "$dir/layout.json" docs/journal/V02/target-layout.json
done
cmp "$scratch/first/examples/vm-rom/target/rgb-vm-rom.gb" "$scratch/second/examples/vm-rom/target/rgb-vm-rom.gb"
for fault in all equal; do
    cp crates/rgb-vm/src/lib.rs "$dir/crates/rgb-vm/src/lib.rs"
    python3 tools/mutate-global-store.py "$dir/crates/rgb-vm/src/lib.rs" "$fault"
    build "$dir"
    if "$python" tools/test-target-vm.py "$target/rgb-vm-rom.gb" "$dir/layout.json" "$dir/fault.json" > "$dir/rejection" 2>&1; then
        echo "Cartridge with a missing global store passed" >&2
        exit 1
    fi
    case "$fault" in
        all) expected="event 1 physical stores: Rust [], C [['globals', 14, 52], ['globals', 15, 18]]" ;;
        equal) expected="event 0 physical stores: Rust [], C [['globals', 14, 16], ['globals', 15, 0]]" ;;
    esac
    grep -F "ValueError: $expected" "$dir/rejection"
done
cp "$scratch/first/examples/vm-rom/target/rgb-vm-rom.gb" "$scratch/first/layout.json" "$scratch/first/report.json" "$evidence/"
echo "Verified both target scripts and the dropped-store control."
