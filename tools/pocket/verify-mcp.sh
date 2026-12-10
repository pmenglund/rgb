#!/bin/sh
set -eu
sh tools/pocket/verify-baseline.sh
root=${RGB_POCKET_EVIDENCE:-target/rgb-pocket/evidence}
run=$(mktemp -d "$root/mcp.XXXXXXXX")
echo "MCP evidence: $run"
cargo build --locked --offline --release --manifest-path pocket/Cargo.toml --bin rgb-pocket-mcp \
    --message-format=json-render-diagnostics > "$run/build.jsonl"
binary=$(jq -ser '.[] | select(.target.name == "rgb-pocket-mcp" and .executable != null) | .executable' "$run/build.jsonl")
python3 -B tools/pocket/test-mcp.py "$binary" "${RGB_POCKET_FIXTURES:-target/rgb-pocket/fixtures}" "$run"
test -s "$run/summary.json"
export RGB_MCP_EVIDENCE="$(CDPATH= cd "$run" && pwd)"
cargo test --locked --offline --release --manifest-path pocket/Cargo.toml -p rgb-pocket-session --test mcp -- --ignored
