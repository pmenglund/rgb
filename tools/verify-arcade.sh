#!/bin/sh
# Select target tools only in the cartridge builder. Pocket uses the host Rust toolchain.
set -eu
umask 077
check=$1
root=${RGB_MULTICART_OUT:-target/multicart}
mkdir -p "$root/verification"
run=$(mktemp -d "$root/verification/$check.XXXXXXXX")
run=$(CDPATH= cd "$run" && pwd)
echo "Arcade $check evidence: $run"
python=${RGB_EMULATOR_PYTHON:-$(
    . tools/multicart-env.sh
    printf '%s\n' "${RGB_EMULATOR_PYTHON:-}"
)}
: "${python:?set RGB_EMULATOR_PYTHON to the pinned PyBoy interpreter}"
sh tools/build-multicart-probe.sh "$run"
case "$check" in
    return|saves)
        cargo test --locked --offline -p rgb-arcade
        set -- --inspect
        if [ "$check" = saves ]; then
            set -- "$@" --save
            cargo test --locked --offline -p rgb-emulator
            cargo test --manifest-path pocket/Cargo.toml --locked --offline --test saves
        fi
        for role in inspected ordinary; do
            if [ "$role" = ordinary ]; then
                shift  # Drop --inspect but keep the battery choice.
            fi
            mkdir "$run/$role"
            cp "$run/pocket-run" "$run/$role/"
            RGB_MULTICART_OUT="$run/$role/cart" cargo xtask multicart "$@" lost-raven pressure-plate lantern-room
            "$python" -B tools/test-arcade-switch.py "$check" "$run/$role" "$run/$role/cart/rgb-multicart.gbc"
        done
        ;;
    inspect)
        "$python" -B tools/arcade-fields.py --check
        "$python" -B tools/test-multicart-layout.py
        cargo build --manifest-path pocket/Cargo.toml --target-dir pocket/target --locked --offline --release --bin rgb-pocket-mcp
        rustc --edition=2021 -O -D warnings examples/lost-raven-rom/tests/routes.rs -o "$run/routes"
        "$run/routes" "$run"
        rustc --edition=2021 -O -D warnings examples/multicart-rom/tests/timing.rs \
            --extern rgb_emulator="$run/librgb_emulator.rlib" -o "$run/timing"
        "$python" -B tools/pocket/test-arcade-inspect.py "$run" "$PWD/pocket/target/release/rgb-pocket-mcp"
        ;;
    *) exit 2 ;;
esac
