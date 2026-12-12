#!/bin/sh
set -eu
python=${RGB_EMULATOR_PYTHON:-python3}
output=${RGB_EVIDENCE_DIR:-target/p02}
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
trap 'exit 1' HUP INT TERM

python3 tools/room-assets.py "$scratch/reference-art"
for file in cells.bin tiles.bin; do
    cmp "$scratch/reference-art/$file" "examples/pressure-plate-rom/assets/$file"
done
sh tools/build-pressure-plate.sh "$output"
sh tools/build-pressure-plate.sh "$scratch/repeat"
cmp "$output/pressure-plate.gb" "$scratch/repeat/pressure-plate.gb"
"$python" tools/test-pressure-plate.py "$output/pressure-plate.gb" "$output"
jq --slurpfile builds docs/journal/V09/plate.json '. + ($builds[0].production | {rom_sha256, boot_frame})' \
    docs/journal/P02/replay.json > "$scratch/expected.json"
cmp "$output/replay.json" "$scratch/expected.json"
cmp "$output/through-door.png" docs/journal/P02/through-door.png

# Exercise both native collision rules in disposable builds.
sh tools/prepare-target-workspace.sh pressure-plate-rom "$scratch/fault"
fixture="$scratch/fault/examples/pressure-plate-rom"
for fault in switch pillar; do
    case "$fault" in
        switch) edit='s/self.door_open = true;/self.door_open = false;/'; checkpoint=plate-opens-door ;;
        pillar) edit='s/WALL | PILLAR | CLOSED_DOOR/WALL | CLOSED_DOOR/'; checkpoint=pillar-blocks ;;
    esac
    sed "$edit" examples/pressure-plate-rom/src/game.rs > "$fixture/src/game.rs"
    (cd "$fixture" && CARGO_NET_OFFLINE=true CARGO_TARGET_DIR="$scratch/fault/target" cargo gb build)
    if "$python" tools/test-pressure-plate.py "$fixture/target/pressure-plate.gb" "$scratch/rejected" > "$scratch/reason" 2>&1; then
        echo "Faulty $fault passed its replay" >&2
        exit 1
    fi
    grep -F "ValueError: $checkpoint: visible map differs" "$scratch/reason"
done
echo "Pressure Plate reproduced its ROM, controller replay and open-door screen."
