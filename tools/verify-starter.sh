#!/bin/sh
set -eu
sh tools/check-target-toolchain.sh
output=${RGB_EVIDENCE_DIR:-target/p03}
"${RGB_EMULATOR_PYTHON:-python3}" tools/test-starter.py "$output"
cmp "$output/starter-test.json" docs/journal/P03/starter-test.json
cmp "$output/changed-game.png" docs/journal/P03/changed-game.png
"${RGB_EMULATOR_PYTHON:-python3}" -B tools/test-game-state.py "$output/inspection"
