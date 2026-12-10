#!/bin/sh
set -eu
cd "$SRCROOT/../../pocket"
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"
case "$ARCHS" in
    arm64) triple=aarch64-apple-darwin ;;
    x86_64) triple=x86_64-apple-darwin ;;
    *) echo "error: Choose one native Mac architecture for Pocket." >&2; exit 1 ;;
esac
required=$(awk -F'"' '/^channel = /{print $2}' rust-toolchain.toml)
test "$(rustc -V | awk '{print $2}')" = "$required" || {
    echo "error: Pocket needs host rustc $required." >&2; exit 1
}
export CARGO_TARGET_DIR="$PROJECT_TEMP_DIR/pocket-rust"
cargo build --locked --offline --release --target "$triple" -p rgb-pocket-ffi
mkdir -p "$BUILT_PRODUCTS_DIR"
# Let Cargo check every build. Keep Xcode's link input untouched on a cache hit.
library="$CARGO_TARGET_DIR/$triple/release/librgb_pocket_ffi.a"
output="$BUILT_PRODUCTS_DIR/librgb_pocket_ffi.a"
if ! cmp -s "$library" "$output"; then
    cp "$library" "$output"
fi
