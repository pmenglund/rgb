#!/bin/sh
set -eu
sh tools/check-target-toolchain.sh
"${RGB_EMULATOR_PYTHON:-python3}" -B tools/test-game-state.py "${RGB_EVIDENCE_DIR:-target/p05}"
