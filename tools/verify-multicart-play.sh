#!/bin/sh
set -eu
if [ "$#" -ne 1 ]; then
    echo 'expected --door or --raven' >&2
    exit 2
fi
case "$1" in
    --door|--raven) ;;
    *) echo 'expected --door or --raven' >&2; exit 2 ;;
esac
umask 077
python=${RGB_EMULATOR_PYTHON:-$(
    . tools/multicart-env.sh
    printf '%s\n' "${RGB_EMULATOR_PYTHON:-}"
)}
: "${python:?set RGB_EMULATOR_PYTHON to the pinned PyBoy interpreter}"
out=${RGB_MULTICART_OUT:-target/multicart}
mkdir -p "$out/verification"
run=$(mktemp -d "$out/verification/play.XXXXXXXX")
run=$(CDPATH= cd "$run" && pwd)
echo "Multicart play evidence: $run"
bins=${RGB_ARCADE_POCKET_BIN_DIR:-"$PWD/pocket/target/release"}
if [ -z "${RGB_ARCADE_POCKET_BIN_DIR:-}" ]; then
    cargo build --manifest-path pocket/Cargo.toml --locked --offline --release \
        --bin rgb-pocket-mcp --bin rgb-pocket-replay --target-dir pocket/target
fi
build() {
    dest=$1 fault=$2
    set -- --inspect
    case ${RGB_ARCADE_PLAY_SAVE:-0} in
        0) ;;
        1) set -- "$@" --save ;;
        *) echo 'RGB_ARCADE_PLAY_SAVE must be 0 or 1' >&2; exit 2 ;;
    esac
    RGB_MULTICART_OUT="$dest" RGB_ARCADE_TEST_MISSED_DOOR="$fault" \
        cargo xtask multicart "$@" lost-raven pressure-plate lantern-room
}
if [ -n "${RGB_ARCADE_CLEAN:-}" ]; then
    clean=$RGB_ARCADE_CLEAN
else
    clean=$run/clean
    build "$clean" ""
fi
if [ "$1" = --door ]; then
    faulty=${RGB_ARCADE_FAULTY:-"$run/faulty"}
    repaired=${RGB_ARCADE_REPAIRED:-"$run/repaired"}
    [ -n "${RGB_ARCADE_FAULTY:-}" ] || build "$faulty" 1
    [ -n "${RGB_ARCADE_REPAIRED:-}" ] || build "$repaired" ""
    "$python" -B tools/pocket/test-arcade-play.py "${1#--}" "$bins" "$run" "$clean" "$faulty" "$repaired"
else
    rustc --edition=2021 -O -D warnings examples/lost-raven-rom/tests/routes.rs -o "$run/routes"
    "$run/routes" "$run"
    sh tools/build-multicart-probe.sh "$run"
    "$python" -B tools/pocket/test-arcade-play.py "${1#--}" "$bins" "$run" "$clean"
fi
