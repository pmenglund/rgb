#!/bin/sh
# Use the pinned target shell. Keep CI builds separate from existing local games.
set -eu
out=${1:?supply a fresh output directory}
mkdir "$out"
export RGB_POCKET_BUILDS="$out" RGB_POCKET_FIXTURES="$out/fixtures" CARGO_NET_OFFLINE=true
# The Pocket target image supplies Clippy and rustdoc through host rustup.
# Use the pinned SM83 PATH again for parity against Python's reference packers.
(
    export PATH="/usr/local/cargo/bin:$PATH"
    cargo fmt --manifest-path tools/rom/Cargo.toml -- --check
    cargo clippy --offline --locked --manifest-path tools/rom/Cargo.toml --all-targets -- -D warnings
    cargo test --offline --locked --manifest-path tools/rom/Cargo.toml --lib --bins
)
python3 -B tools/test-rom-tools.py
sh tools/build-demo.sh "$out/p01/rust"
sh tools/build-pressure-plate.sh "$out/p02"
# The offline target container has no emulator. Bind this build to the exact
# ROM measured by the selected compact sweep, without shipping the test ROM.
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
trap 'exit 1' HUP INT TERM
sh tools/build-benchmark.sh "$scratch/bench"
journal=docs/journal/$(cat reference/vm-revision)
expected=$(jq -er .rust_rom_sha256 "$journal/compact.json")
printf '%s  %s\n' "$expected" "$scratch/bench/examples/bench-rom/target/rgb-bench-rom.gb" | shasum -a 256 -c -
sh tools/pocket/fixtures.sh
# Keep the plain and inspected cartridges separate from reviewed production fixtures.
RGB_MULTICART_OUT="$out/multicart" sh tools/build-multicart.sh lost-raven pressure-plate lantern-room
RGB_MULTICART_OUT="$out/arcade" RGB_MULTICART_INSPECT=1 RGB_MULTICART_SAVE=1 \
    sh tools/build-multicart.sh lost-raven pressure-plate lantern-room
