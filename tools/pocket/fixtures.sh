#!/bin/sh
# Run after verify-demo and verify-pressure-plate in the target shell.
set -eu
python3 -B tools/pocket/fixtures.py "${RGB_POCKET_FIXTURES:-target/rgb-pocket/fixtures}"
sh tools/check-target-toolchain.sh
exec python3 -B tools/pocket/build-inspection.py "${RGB_POCKET_FIXTURES:-target/rgb-pocket/fixtures}"
