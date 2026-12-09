#!/bin/sh
set -eu
sh tools/pocket/verify-baseline.sh
root=${RGB_POCKET_EVIDENCE:-target/rgb-pocket/evidence}
run=$(mktemp -d "$root/inspect.XXXXXXXX")
echo "Inspection evidence: $run"
export RGB_INSPECT_EVIDENCE="$(CDPATH= cd "$run" && pwd)"
export RGB_POCKET_FIXTURES="$(CDPATH= cd "${RGB_POCKET_FIXTURES:-target/rgb-pocket/fixtures}" && pwd)"
test -s "$RGB_POCKET_FIXTURES/inspection/manifest.json" || {
    echo "Build named inspection fixtures with sh tools/pocket/fixtures.sh in the target shell." >&2
    exit 1
}
cargo test --locked --offline -p rgb-inspect
cargo test --manifest-path pocket/Cargo.toml --locked --offline --release -p rgb-pocket-session --lib --test inspection -- --include-ignored
python3 -B tools/pocket/test-inspect.py "$run"
