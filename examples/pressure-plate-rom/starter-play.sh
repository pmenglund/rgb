#!/bin/sh
set -eu
cd "$(dirname "$0")"
export EMULATOR="$PWD/tools/rgb-emulator"
exec cargo gb run
