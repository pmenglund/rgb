#!/bin/sh
# SPDX-License-Identifier: MIT
# The host and the pinned target compiler have different roles.
set -eu
umask 077
cd "$(dirname "$0")/../.."
support="${1:-$HOME/Library/Application Support/RGB Studio}"
mkdir -p "$support"
test "$(cd "$support" && pwd -P)" = "$support"
test "$(stat -f %Lp "$support")" = 700
export CARGO_NET_OFFLINE=true
mkdir -p target/studio-examples
cargo build --manifest-path pocket/Cargo.toml --locked --offline -p rgb-pocket-ffi
xcrun swiftc -parse-as-library -import-objc-header pocket/ffi/include/RGBPocket.h \
    apps/StudioKit/Sources/StudioKit/Selection.swift apps/StudioKit/Sources/StudioKit/Handoff.swift \
    tools/studio/Observe.swift pocket/target/debug/librgb_pocket_ffi.a -framework Security -o target/studio-examples/observe
kit="${RGB_STUDIO_TARGET_KIT:-$HOME/.local/share/rgb/sm83}"
work=$(mktemp -d "$support/examples.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
PATH="$kit/rust-z80/build/aarch64-apple-darwin/stage1/bin:$kit/packager/bin:$PATH" python3 -B tools/studio/door.py "$work/Builds"
mkdir "$work/Replays"
target/studio-examples/observe "$work/Builds" "$work/Replays"
python3 -B tools/studio/compare_test.py "$work"
for group in Builds Replays; do
    mkdir -p "$support/$group"
    test ! -L "$support/$group"
    test "$(stat -f %Lp "$support/$group")" = 700
    for fixture in "$work/$group"/*; do
        dest="$support/$group/$(basename "$fixture")"
        if test -e "$dest"; then
            test ! -L "$dest"
            diff -qr "$fixture" "$dest"
        else
            mv "$fixture" "$dest"
        fi
    done
done
