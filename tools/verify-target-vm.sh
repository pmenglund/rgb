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
journal=docs/journal/$(cat reference/vm-revision)
jq --slurpfile builds "$journal/roms.json" '.rom_sha256 = $builds[0].vm_test_rom_sha256' docs/journal/V02/target-traces.json > "$scratch/expected.json"
for run in first second; do
    dir="$scratch/$run"
    sh tools/prepare-target-workspace.sh vm-rom "$dir"
    build "$dir"
    "$python" tools/test-target-vm.py "$target/rgb-vm-rom.gb" "$dir/layout.json" "$dir/report.json"
    cmp "$dir/report.json" "$scratch/expected.json"
    cmp "$dir/layout.json" "$journal/target-layout.json"
done
cmp "$scratch/first/examples/vm-rom/target/rgb-vm-rom.gb" "$scratch/second/examples/vm-rom/target/rgb-vm-rom.gb"
for fault in all equal-input equal-const equal-set; do
    cp crates/rgb-vm/src/fixed.rs "$dir/crates/rgb-vm/src/fixed.rs"
    python3 tools/mutate-global-store.py "$dir/crates/rgb-vm/src/fixed.rs" "$fault"
    build "$dir"
    if "$python" tools/test-target-vm.py "$target/rgb-vm-rom.gb" "$dir/layout.json" "$dir/fault.json" > "$dir/rejection" 2>&1; then
        echo "Cartridge with a missing global store passed" >&2
        exit 1
    fi
    case "$fault" in
        all) expected="event 1 physical stores: Rust [], C [['globals', 14, 52], ['globals', 15, 18]] (stack-and-wait, opcode 0x13)" ;;
        equal-input) expected="event 0 physical stores: Rust [], C [['globals', 14, 16], ['globals', 15, 0]] (input-and-exception, opcode 0x54)" ;;
        equal-const) expected="event 0 physical stores: Rust [], C [['globals', 14, 16], ['globals', 15, 0]] (equal-assignments, opcode 0x14)" ;;
        equal-set) expected="event 1 physical stores: Rust [], C [['globals', 14, 16], ['globals', 15, 0]] (equal-assignments, opcode 0x13)" ;;
    esac
    echo "Rejected $fault store fault"
    grep -F "ValueError: $expected" "$dir/rejection"
done
cp "$scratch/first/examples/vm-rom/target/rgb-vm-rom.gb" "$scratch/first/layout.json" "$scratch/first/report.json" "$evidence/"
echo "Verified the original scripts, equal assignments and four dropped-store controls."
