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
    case "$rom" in
        *.gbc) export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }--cfg rgb_starter_gbc" ;;
    esac
}
if [ "$#" -eq 1 ] && [ "$1" = --build-only ]; then
    prepare
    cargo gb build
    exec sh tools/rom-tool inspect --release "$rom"
fi
case "${1-}" in
    --build-report)
        prepare
        cargo gb build >&2
        sh tools/rom-tool inspect --release "$rom" >&2
        printf '%s\n' "$rom"
        exit ;;
    --preview)
        prepare
        cargo gb build >&2
        printf '%s\n' "$rom"
        exit ;;
    --debug-build)
        prepare
        export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }--cfg rgb_inspect"
        cargo gb build >&2
        exec sh tools/rom-tool inspect "$rom" ;;
    --test)
        shift
        prepare
        python=${RGB_EMULATOR_PYTHON:-python3}
        "$python" -B -c 'import pyboy, numpy' || {
            echo "Headless tests require PyBoy. Run rgb setup --pyboy." >&2
            exit 1
        }
        export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }--cfg rgb_inspect"
        cargo gb build
        inspected=$(sh tools/rom-tool inspect "$rom")
        exec "$python" -B tools/game_test.py "$inspected" "$@" ;;
esac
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
