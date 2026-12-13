#!/bin/sh
# Build the headless Pocket reader with the same host compiler as the core.
set -eu
out=$1
rustc --edition=2021 -O --crate-name rgb_emulator --crate-type rlib \
    crates/rgb-emulator/src/lib.rs -o "$out/librgb_emulator.rlib"
rustc --edition=2021 -O -D warnings examples/multicart-rom/tests/pocket.rs \
    --extern rgb_emulator="$out/librgb_emulator.rlib" -o "$out/pocket-run"
