#!/bin/sh
set -eu
cd "$(dirname "$0")"
. ./tools/target-env.sh
unset RGB_INSPECT_BUILD
prepare() {
    sh tools/check-target-toolchain.sh
    case "$(cat .rgb-project)" in
        rgb-starter-v1) rom=target/pressure-plate.gb ;;
        rgb-starter-v2) rom=$(sh tools/rom-tool inspect --configure) ;;
        *) echo "Unrecognized RGB project" >&2; exit 1 ;;
    esac
}
if [ "$#" -eq 1 ] && [ "$1" = --build-only ]; then
    prepare
    cargo gb build
    exec sh tools/rom-tool inspect --release "$rom"
fi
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
    *) echo "Usage: ./play [--pyboy] [--inspect] | ./play --build-only" >&2; exit 2 ;;
esac
prepare
exec cargo gb run
