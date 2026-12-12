#!/bin/sh
set -eu
output=${1:-target/p02}
sh tools/check-target-toolchain.sh
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
trap 'exit 1' HUP INT TERM
sh tools/prepare-target-workspace.sh pressure-plate-rom "$scratch"
example="$scratch/examples/pressure-plate-rom"
(cd "$example" && CARGO_NET_OFFLINE=true CARGO_TARGET_DIR="$scratch/target" cargo gb build)
cmp "$scratch/Cargo.lock" examples/pressure-plate-rom/Cargo.lock
mkdir -p "$output"
cp "$example/target/pressure-plate.gb" "$output/pressure-plate.gb"
cp "$example/target/pressure-plate.elf" "$output/pressure-plate.elf"
echo "$output/pressure-plate.gb"
