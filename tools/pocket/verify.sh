#!/bin/sh
# Keep raw results local. Export only the explicitly selected evidence directory.
set -eu
root=${RGB_POCKET_EVIDENCE:-target/rgb-pocket/evidence}
mkdir -p "$root"
run=$(mktemp -d "$root/scripted.XXXXXXXX")
run=$(CDPATH= cd "$run" && pwd)
echo "Scripted evidence: $run/share"
export RGB_POCKET_EVIDENCE="$run/raw" CARGO_NET_OFFLINE=true
export RGB_POCKET_FIXTURES="${RGB_POCKET_FIXTURES:-target/rgb-pocket/fixtures}"
export RGB_POCKET_REVISION="${RGB_POCKET_REVISION:-$(git rev-parse HEAD)}"
mkdir "$run/raw"
stage=inputs
started=$(date +%s)
finish() {
    status=$?
    trap - EXIT
    python3 -B tools/pocket/evidence.py collect "$run" "$stage" "$status" "$started"
    python3 -B tools/pocket/evidence.py verify "$run/share" "$status"
    exit "$status"
}
trap finish EXIT
for input in manifest.json lantern-room.gb pressure-plate.gb inspection/manifest.json \
    inspection/named.gb inspection/named.inspect.json inspection/faulty.gb inspection/faulty.inspect.json \
    inspection/extended.gb inspection/extended.inspect.json; do
    test -s "$RGB_POCKET_FIXTURES/$input" || {
        echo "Missing Pocket fixture $input. Run sh tools/pocket/fixtures.sh in the target shell." >&2
        exit 1
    }
done
stage=host
python3 -B tools/pocket/test-export.py
python3 -B tools/pocket/test-compiler-cache.py
python3 -B tools/pocket/test-pr-workflow.py
python3 -B tools/pocket/test-arcade-hardware.py
cargo fmt --all --check
cargo test --workspace --locked --offline
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo fmt --manifest-path pocket/Cargo.toml --all --check
cargo test --manifest-path pocket/Cargo.toml --workspace --locked --offline
cargo clippy --manifest-path pocket/Cargo.toml --workspace --all-targets --locked --offline -- -D warnings
for stage in contracts games session inspect mcp ffi; do
    sh "tools/pocket/verify-$stage.sh"
done
stage=replay
for role in named faulty; do
    sh tools/pocket/replay.sh headless "$run"/raw/mcp.*/"$role/replay.json"
done
stage=evidence
# Check collection and rejection controls before declaring success. Use a
# disposable copy so a failed check still gets a failure manifest.
python3 -B tools/pocket/test-evidence.py "$run"
stage=complete
