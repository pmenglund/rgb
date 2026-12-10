#!/bin/sh
set -eu
cd "$(dirname "$0")"
case "$#:${1-}" in
    0:) ;;
    1:--inspect)
        export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }--cfg rgb_inspect"
        export RGB_INSPECT_BUILD=1 ;;
    *) echo "Usage: ./play [--inspect]" >&2; exit 2 ;;
esac
export EMULATOR="$PWD/tools/rgb-emulator"
exec cargo gb run
