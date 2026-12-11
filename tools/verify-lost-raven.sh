#!/bin/sh
# Build twice and drive the same physical button sequences through both cores.
set -eu
out=target/lost-raven
game=examples/lost-raven-rom
python=${RGB_EMULATOR_PYTHON:?set RGB_EMULATOR_PYTHON to the pinned PyBoy interpreter}
sh tools/build-lost-raven.sh
cp "$out/lost-raven.gbc" "$out/first.gbc"
sh tools/build-lost-raven.sh
cmp "$out/first.gbc" "$out/lost-raven.gbc"
for suite in game music; do
    rustc --edition=2021 --test -D warnings "$game/tests/$suite.rs" -o "$out/$suite-tests"
    "$out/$suite-tests"
done
rustc --edition=2021 -O -D warnings "$game/tests/routes.rs" -o "$out/routes"
"$out/routes" "$out"
"$python" -B "$game/tests/replay.py" six bare return retry
# The core has no dependencies. Compile the host probe with the selected
# rustc so its metadata always matches, even in a mixed host/SM83 shell.
rustc --edition=2021 -O --crate-name rgb_emulator --crate-type rlib \
    crates/rgb-emulator/src/lib.rs -o "$out/librgb_emulator.rlib"
rustc --edition=2021 -O -D warnings "$game/tests/pocket.rs" \
    --extern rgb_emulator="$out/librgb_emulator.rlib" -o "$out/pocket-run"
"$out/pocket-run" six bare return retry
