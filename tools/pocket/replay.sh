#!/bin/sh
set -eu
test "$#" = 2 && test "$(basename "$2")" = replay.json || {
    echo 'Usage: sh tools/pocket/replay.sh headless|console DIRECTORY/replay.json' >&2; exit 1
}
dir=$(CDPATH= cd "$(dirname "$2")" && pwd)
fixtures=${RGB_POCKET_FIXTURES:-target/rgb-pocket/fixtures}
root=${RGB_POCKET_EVIDENCE:-target/rgb-pocket/evidence}
mkdir -p "$root"
out=$(mktemp -d "$root/replay.XXXXXXXX")
export RGB_POCKET_EVIDENCE="$out"
rom=$(python3 -B tools/pocket/select-fixture.py "$dir/replay.json" "$fixtures")
case "$1" in
    headless)
        cargo build --locked --offline --release --manifest-path pocket/Cargo.toml --bin rgb-pocket-replay \
            --message-format=json-render-diagnostics > "$out/build.jsonl"
        binary=$(jq -ser '.[] | select(.target.name == "rgb-pocket-replay" and .executable != null) | .executable' "$out/build.jsonl")
        set -- "$dir" "$rom"
        if test -f "${rom%.gb}.inspect.json"; then set -- "$@" "${rom%.gb}.inspect.json"; fi
        "$binary" "$@" ;;
    console)
        sh tools/pocket/build-console-check.sh "$out"
        "$out/Exercise" replay "$rom" "$dir" ;;
    *) echo "Unknown replay mode." >&2; exit 1 ;;
esac
