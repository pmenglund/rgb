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
. tools/multicart-env.sh
sh tools/check-target-toolchain.sh
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM
export CARGO_NET_OFFLINE=true
export CARGO_TARGET_DIR="$work/target"
RGB_MULTICART_GAMES=$(IFS=,; printf '%s' "$*")
export RGB_MULTICART_GAMES
python3 -B tools/package-multicart.py prepare "$work"
game="$work/examples/multicart-rom"
(cd "$game" && cargo metadata --locked --offline --format-version=1 >/dev/null && cargo gb build)
cmp examples/multicart-rom/Cargo.lock "$work/Cargo.lock"
llvm=${RGB_LLVM_BIN:-$(rustc --print sysroot)/../llvm/bin}
case ",$RGB_MULTICART_GAMES," in
    *,lost-raven,*) rustc --edition=2021 examples/lost-raven-rom/export.rs -o "$work/export" ;;
esac
python3 -B tools/package-multicart.py pack "$work" "$llvm" "${RGB_MULTICART_OUT:-target/multicart}"
