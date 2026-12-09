#!/bin/sh
set -eu
fixtures=${RGB_POCKET_FIXTURES:-target/rgb-pocket/fixtures}
root=${RGB_POCKET_EVIDENCE:-target/rgb-pocket/evidence}
mkdir -p "$root"
run=$(mktemp -d "$root/baseline.XXXXXXXX")
echo "Pocket evidence: $run"
required=$(jq -er .tools.host.rustc reference/rgb-pocket.json)
if [ "$(rustc -V | awk '{print $2}')" != "$required" ]; then
    echo "Pocket requires host rustc $required. Leave the SM83 shell first." >&2
    exit 1
fi
cargo build --quiet --locked --offline --manifest-path pocket/Cargo.toml \
    --bin rgb-pocket-session --message-format=json-render-diagnostics > "$run/build.jsonl"
binary=$(jq -ser '.[] | select(.target.name == "rgb-pocket-session" and .executable != null)
    | .executable' "$run/build.jsonl")
if ! "$binary" "$fixtures" > "$run/verified.json" 2> "$run/diagnostics.log"; then
    cat "$run/diagnostics.log" >&2
    exit 1
fi
python3 -B tools/pocket/test-fixtures.py "$binary" "$fixtures" "$run/rejections.json"
echo "Verified both production ROMs and rejected invalid fixtures."
