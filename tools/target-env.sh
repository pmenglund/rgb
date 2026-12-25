# Source from the checkout or standalone game root, only for target commands.
# Never put the target compiler on the host shell's PATH.
rgb_home="${HOME:?Set HOME to your home directory}/.local/share/rgb/sm83"
if [ -d "$rgb_home" ]; then
    python3 -IB tools/managed_tools.py >&2 || return 1
    rgb_compiler=$(rustc -vV 2>/dev/null || true)
    rgb_host=$(printf '%s\n' "$rgb_compiler" | sed -n 's/^host: //p')
    rgb_stage="$rgb_home/rust-z80/build/$rgb_host/stage1/bin"
    if [ -n "$rgb_host" ] && [ -x "$rgb_stage/rustc" ]; then
        rgb_pin=$(jq -er .rust.commit reference/rust-target.json)
        if ! printf '%s\n' "$rgb_compiler" | grep -Fxq "commit-hash: $rgb_pin"; then
            export PATH="$rgb_stage:$rgb_home/packager/bin:$PATH"
        fi
    fi
    if ! command -v cargo-gb >/dev/null && [ -x "$rgb_home/packager/bin/cargo-gb" ]; then
        export PATH="$rgb_home/packager/bin:$PATH"
    fi
    if [ -z "${RGB_EMULATOR_PYTHON:-}" ] && [ -x "$rgb_home/emulator/bin/python" ]; then
        export RGB_EMULATOR_PYTHON="$rgb_home/emulator/bin/python"
    fi
fi
if [ -z "${RGB_POCKET_APP:-}" ]; then
    for rgb_app in "$rgb_home/RGBPocket.app" "$HOME/Applications/RGBPocket.app" /Applications/RGBPocket.app; do
        if [ -x "$rgb_app/Contents/MacOS/RGBPocket" ]; then
            export RGB_POCKET_APP="$rgb_app"
            break
        fi
    done
fi
# Raven artwork uses strict zip. Apple's system python3 can be older than 3.10.
if [ -z "${RGB_BUILD_PYTHON:-}" ]; then
    if [ -x "$rgb_home/emulator/bin/python3" ]; then
        export RGB_BUILD_PYTHON="$rgb_home/emulator/bin/python3"
    elif command -v python3.13 >/dev/null; then
        export RGB_BUILD_PYTHON=python3.13
    else
        export RGB_BUILD_PYTHON=python3
    fi
fi
