#!/bin/sh
set -eu
fixtures=${RGB_POCKET_FIXTURES:-target/rgb-pocket/fixtures}
root=${RGB_POCKET_EVIDENCE:-target/rgb-pocket/evidence}
mkdir -p "$root"
run=$(mktemp -d "$root/games.XXXXXXXX")
echo "Game evidence: $run"
sh tools/pocket/verify-baseline.sh
cargo build --locked --offline --release --manifest-path pocket/Cargo.toml \
    --bin rgb-pocket --message-format=json-render-diagnostics > "$run/build.jsonl"
binary=$(jq -ser '.[] | select(.target.name == "rgb-pocket" and .executable != null) | .executable' "$run/build.jsonl")
python3 -B tools/pocket/test-games.py "$binary" "$fixtures" "$run"
