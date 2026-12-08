#!/bin/sh
set -eu
sh tools/check-target-toolchain.sh
"${RGB_EMULATOR_PYTHON:-python3}" tools/test-live-screen.py "${RGB_EVIDENCE_DIR:-target/p04}"
