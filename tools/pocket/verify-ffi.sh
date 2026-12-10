#!/bin/sh
set -eu
root=${RGB_POCKET_EVIDENCE:-target/rgb-pocket/evidence}
mkdir -p "$root"
run=$(mktemp -d "$root/ffi.XXXXXXXX")
cargo build --locked --offline --release --manifest-path pocket/Cargo.toml -p rgb-pocket-ffi \
    --message-format=json-render-diagnostics > "$run/build.jsonl"
lib=$(jq -ser '.[] | select(.target.name == "rgb_pocket_ffi" and .filenames != null) | .filenames[] | select(endswith(".a"))' "$run/build.jsonl")
case "$(uname)" in
    Darwin) set -- -framework Security -framework CoreFoundation ;;
    Linux) set -- -ldl -lpthread -lm ;;
    *) exit 1 ;;
esac
cc -std=c11 -Wall -Wextra -Werror -Ipocket/ffi/include pocket/ffi/tests/bridge.c "$lib" "$@" -o "$run/bridge"
printf 'bad header' > "$run/invalid"
"$run/bridge" "${RGB_POCKET_FIXTURES:-target/rgb-pocket/fixtures}/lantern-room.gb" \
    "$run/invalid" "$run/export" "$run/fault.gb"
sh tools/pocket/replay.sh headless "$run/export/replay.json"
