#!/bin/sh
set -eu
test "$(uname)" = Darwin || { echo 'The console requires macOS.' >&2; exit 1; }
out=$1
mkdir -p "$out"
cargo build --locked --offline --release --manifest-path pocket/Cargo.toml -p rgb-pocket-ffi \
    --message-format=json-render-diagnostics > "$out/console-build.jsonl"
lib=$(jq -ser '.[] | select(.target.name == "rgb_pocket_ffi" and .filenames != null) | .filenames[] | select(endswith(".a"))' "$out/console-build.jsonl")
xcrun swiftc -parse-as-library -module-name RGBPocket -D POCKET_EXERCISE \
    -module-cache-path "$out/modules" -import-objc-header pocket/ffi/include/RGBPocket.h \
    apps/RGBPocket/RGBPocket/*.swift apps/StudioKit/Sources/StudioKit/*.swift apps/RGBPocket/Tests/Exercise.swift \
    "$lib" -framework Security -o "$out/Exercise"
