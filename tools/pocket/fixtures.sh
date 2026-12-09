#!/bin/sh
# Run after verify-demo and verify-pressure-plate in the target shell.
set -eu
exec python3 -B tools/pocket/fixtures.py "${RGB_POCKET_FIXTURES:-target/rgb-pocket/fixtures}"
