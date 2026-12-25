#!/bin/sh
# Use the independent verification interpreter for the Python reference packers.
set -eu
cargo test --locked --offline --manifest-path tools/rom/Cargo.toml --target-dir "${CARGO_TARGET_DIR:-target}/rgb-tools"
. tools/target-env.sh
sh tools/check-target-toolchain.sh
exec "${RGB_EMULATOR_PYTHON:-python3}" -B tools/test-rom-tools.py
