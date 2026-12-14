# Sourced only by the multicart scripts. Prefer an active T01 shell.
# Look in the documented per-user build directory, never in the checkout.
if [ -n "${HOME:-}" ] && [ -d "$HOME/.local/share/rgb/sm83" ]; then
    rgb_build="$HOME/.local/share/rgb/sm83"
    rgb_compiler=$(rustc -vV)
    rgb_host=$(printf '%s\n' "$rgb_compiler" | sed -n 's/^host: //p')
    rgb_stage="$rgb_build/rust-z80/build/$rgb_host/stage1/bin"
    rgb_pin=$(jq -er .rust.commit reference/rust-target.json)
    if [ -x "$rgb_stage/rustc" ] && ! printf '%s\n' "$rgb_compiler" | grep -Fxq "commit-hash: $rgb_pin"; then
        # The pinned Python also handles artwork and generated room assets.
        export PATH="$rgb_stage:$rgb_build/packager/bin:$rgb_build/emulator/bin:$PATH"
    fi
    if [ -z "${RGB_EMULATOR_PYTHON:-}" ] && [ -x "$rgb_build/emulator/bin/python" ]; then
        export RGB_EMULATOR_PYTHON="$rgb_build/emulator/bin/python"
    fi
fi
