#!/bin/sh
set -eu
cd "$(dirname "$0")"
export EMULATOR="$PWD/tools/rgb-emulator"
if [ "${1-}" = --pyboy ]; then
    shift
elif [ "$(uname -s)" = Darwin ]; then
    export EMULATOR="$PWD/tools/rgb-pocket"
fi
case "$#:${1-}" in
    0:) ;;
    1:--inspect)
        export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }--cfg rgb_inspect"
        export RGB_INSPECT_BUILD=1 ;;
    *) echo "Usage: ./play [--pyboy] [--inspect]" >&2; exit 2 ;;
esac
exec cargo gb run
