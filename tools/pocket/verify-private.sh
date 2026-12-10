#!/bin/sh
# The manifest path never enters Cargo, a report, or a shared evidence directory.
set -eu
test "$#" = 1 || { echo "Supply an external private manifest." >&2; exit 2; }
test -z "${CI:-}" || { echo "Private playback is local only." >&2; exit 2; }
umask 077
build=$(cargo build --offline --locked --release --manifest-path pocket/Cargo.toml --bin rgb-pocket-compat \
    --message-format=json-render-diagnostics)
probe=$(printf '%s\n' "$build" | jq -ser '.[] | select(.target.name == "rgb-pocket-compat" and .executable != null) | .executable')
printf '%s' "$1" | "${RGB_EMULATOR_PYTHON:?select the pinned PyBoy environment}" -B tools/pocket/compare-private.py "$probe"
