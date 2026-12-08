#!/bin/sh
# Local T02 cartridge build and emulator replay. Run from the repository root.
set -eu
root=$(pwd -P)
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
trap 'exit 1' HUP INT TERM
python=${RGB_EMULATOR_PYTHON:-python3}
fixture="$root/examples/input-rom"
evidence=${RGB_EVIDENCE_DIR:-target/t02}
mkdir -p "$evidence"
# T01 verifies the pinned compiler/linker, packager, emulator and known boot ROM.
sh tools/verify-target.sh

build_rom() {
    dir=$1
    (cd "$dir" && CARGO_NET_OFFLINE=true CARGO_TARGET_DIR="$dir/target" cargo gb build)
    cmp "$dir/Cargo.lock" "$fixture/Cargo.lock"
}
for run in first second; do
    dir="$scratch/$run"
    mkdir "$dir"
    cp -R "$fixture/src" "$fixture/Cargo.toml" "$fixture/Cargo.lock" "$fixture/header.toml" "$dir/"
    build_rom "$dir"
    "$python" tools/test-input-rom.py "$dir/target/rgb-input.gb" "$dir/report.json" --capture "$dir/right.png"
done
cmp "$scratch/first/target/rgb-input.gb" "$scratch/second/target/rgb-input.gb"
cmp "$scratch/first/report.json" "$scratch/second/report.json"
cmp "$scratch/first/right.png" "$scratch/second/right.png"
cmp "$scratch/first/right.png" docs/journal/T02/right.png
cmp "$scratch/first/report.json" docs/journal/T02/replay.json

# Recompile two faulty cartridges. Require the expected reason for each rejection.
dir="$scratch/second"
for fault in held early; do
    case "$fault" in
        held)
            sed 's/let pressed = held \& !previous;/let pressed = held;/' "$fixture/src/lib.rs" > "$dir/src/lib.rs"
            reason='unexpected tile writes on hold' ;;
        early)
            sed 's/while read(LY) < 144 {}/while read(LY) < 143 {}/' "$fixture/src/lib.rs" > "$dir/src/lib.rs"
            reason='gameplay tile write outside VBlank' ;;
    esac
    build_rom "$dir"
    if "$python" tools/test-input-rom.py "$dir/target/rgb-input.gb" "$dir/fault.json" > "$dir/rejection" 2>&1; then
        echo "Faulty $fault cartridge passed its replay" >&2
        exit 1
    fi
    grep -F "ValueError: $reason" "$dir/rejection"
done
cp "$scratch/first/target/rgb-input.gb" "$scratch/first/report.json" "$scratch/first/right.png" "$evidence/"
echo "T02 cartridge and replay verified in $evidence"
