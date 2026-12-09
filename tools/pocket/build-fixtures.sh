#!/bin/sh
# Use the pinned target shell. Keep CI builds separate from existing local games.
set -eu
out=${1:?supply a fresh output directory}
mkdir "$out"
export RGB_POCKET_BUILDS="$out" RGB_POCKET_FIXTURES="$out/fixtures" CARGO_NET_OFFLINE=true
sh tools/build-demo.sh "$out/p01/rust"
sh tools/build-pressure-plate.sh "$out/p02"
sh tools/pocket/fixtures.sh
