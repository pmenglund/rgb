#!/bin/sh
set -eu
sh tools/pocket/verify-baseline.sh
root=${RGB_POCKET_EVIDENCE:-target/rgb-pocket/evidence}
run=$(mktemp -d "$root/session.XXXXXXXX")
echo "Session evidence: $run"
export RGB_SESSION_EVIDENCE="$(CDPATH= cd "$run" && pwd)"
export RGB_POCKET_FIXTURES="$(CDPATH= cd "${RGB_POCKET_FIXTURES:-target/rgb-pocket/fixtures}" && pwd)"
cargo test --locked --offline --release --manifest-path pocket/Cargo.toml -p rgb-pocket-session --lib
cargo test --locked --offline --release --manifest-path pocket/Cargo.toml -p rgb-pocket-session --test session -- --include-ignored --test-threads=1
test -s "$run/memory.json"
for game in lantern-room pressure-plate; do
    test -s "$run/$game/replay.json"
    test -s "$run/$game/divergence.json"
done
python3 -B tools/pocket/test-session.py "$run"
