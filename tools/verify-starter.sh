#!/bin/sh
set -eu
sh tools/check-target-toolchain.sh
output=${RGB_EVIDENCE_DIR:-target/p03}
"${RGB_EMULATOR_PYTHON:-python3}" -B tools/test-starter.py "$output"
jq --slurpfile builds docs/journal/V09/plate.json '
    .default_rom_sha256 = $builds[0].production.rom_sha256 |
    .edited_replay += ($builds[0].edited | {rom_sha256, boot_frame})' docs/journal/P03/starter-test.json > "$output/expected.json"
cmp "$output/starter-test.json" "$output/expected.json"
cmp "$output/changed-game.png" docs/journal/P03/changed-game.png
"${RGB_EMULATOR_PYTHON:-python3}" -B tools/test-game-state.py "$output/inspection"
"${RGB_EMULATOR_PYTHON:-python3}" -B tools/test-authoring.py
