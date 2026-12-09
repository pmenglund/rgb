#!/bin/sh
set -eu
root=${RGB_POCKET_EVIDENCE:-target/rgb-pocket/evidence}
fixtures=${RGB_POCKET_FIXTURES:-target/rgb-pocket/fixtures}
mkdir -p "$root"
out=$(mktemp -d "$root/console.XXXXXXXX")
echo "Console evidence: $out"
sh tools/pocket/verify-ffi.sh
sh tools/pocket/build-console-check.sh "$out"
"$out/Exercise" play "$fixtures/lantern-room.gb" "$out" docs/journal/P01/comparison.json
cargo build --locked --offline --release --manifest-path pocket/Cargo.toml --bin rgb-pocket-mcp \
    --message-format=json-render-diagnostics > "$out/mcp-build.jsonl"
binary=$(jq -ser '.[] | select(.target.name == "rgb-pocket-mcp" and .executable != null) | .executable' "$out/mcp-build.jsonl")
python3 -B tools/pocket/test-mcp.py "$binary" "$fixtures" "$out" "$out/Exercise"
