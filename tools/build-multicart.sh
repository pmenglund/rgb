#!/bin/sh
# Stage the three games as Rust libraries. Keep standalone manifests and
# lockfiles outside the temporary workspace immutable.
set -eu
case $# in 2|3) ;; *) echo 'Choose two or three games' >&2; exit 2 ;; esac
for game in "$@"; do
    case "$game" in lost-raven|pressure-plate|lantern-room) ;;
        *) echo 'Unknown multicart game' >&2; exit 2 ;;
    esac
done
inspect=${RGB_MULTICART_INSPECT:-0}
save=${RGB_MULTICART_SAVE:-0}
case "$inspect:$save:${RGB_ARCADE_TEST_MISSED_DOOR:-0}" in
    0:0:0) profile= ;;
    0:1:0) profile=/save ;;
    1:0:0|1:0:1) profile=/inspect ;;
    1:1:0|1:1:1) profile=/inspect-save ;;
    *) echo 'Invalid multicart profile or inspect-only door test' >&2; exit 2 ;;
esac
out=${RGB_MULTICART_OUT:-target/multicart$profile}
. tools/target-env.sh
sh tools/check-target-toolchain.sh
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM
export CARGO_NET_OFFLINE=true
export CARGO_TARGET_DIR="$work/target"
# cargo-gb adds the cartridge cfgs through RUSTFLAGS. Cargo would give an
# inherited CARGO_ENCODED_RUSTFLAGS precedence over those and the profile.
unset CARGO_ENCODED_RUSTFLAGS
if [ "$inspect" = 1 ]; then
    RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }--cfg arcade_inspect"
    export RUSTFLAGS
fi
if [ "$save" = 1 ]; then
    RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }--cfg arcade_save"
    export RUSTFLAGS
fi
RGB_MULTICART_GAMES=$(IFS=,; printf '%s' "$*")
export RGB_MULTICART_GAMES
"${RGB_BUILD_PYTHON:-python3}" -B tools/package-multicart.py prepare "$work"
game="$work/examples/multicart-rom"
(cd "$game" && cargo metadata --locked --offline --format-version=1 >/dev/null && cargo gb build)
cmp examples/multicart-rom/Cargo.lock "$work/Cargo.lock"
llvm=${RGB_LLVM_BIN:-$(rustc --print sysroot)/../llvm/bin}
case ",$RGB_MULTICART_GAMES," in
    *,lost-raven,*) rustc --edition=2021 examples/lost-raven-rom/export.rs -o "$work/export" ;;
esac
"${RGB_BUILD_PYTHON:-python3}" -B tools/package-multicart.py pack "$work" "$llvm" "$out"
