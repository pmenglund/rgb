#!/bin/sh
set -eu
root=${RGB_POCKET_EVIDENCE:-target/rgb-pocket/evidence}
mkdir -p "$root"
out=$(mktemp -d "$root/compat.XXXXXXXX")
echo "Compatibility evidence: $out"
cargo build --offline --locked --release --manifest-path pocket/Cargo.toml --bin rgb-pocket-compat \
    --message-format=json-render-diagnostics > "$out/build.jsonl"
probe=$(jq -ser '.[] | select(.target.name == "rgb-pocket-compat" and .executable != null) | .executable' "$out/build.jsonl")
python3 -B tools/pocket/test-hardware.py "${RGB_POCKET_DIAGNOSTICS:-${RGB_POCKET_COMPAT:-target/rgb-pocket/compat}/diagnostics}"
exec "${RGB_EMULATOR_PYTHON:?select the pinned PyBoy environment}" -B tools/pocket/compare-public.py \
    "$probe" "${RGB_POCKET_COMPAT:-target/rgb-pocket/compat}" "$out"
