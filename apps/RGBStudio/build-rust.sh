#!/bin/sh
set -eu
cd "$SRCROOT/../.."
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"
export CARGO_TARGET_DIR="$PROJECT_TEMP_DIR/studio-rust"
cargo build --manifest-path tools/studio/Cargo.toml --release --locked --offline --bin rgb-studio
dest="$TARGET_BUILD_DIR/$CONTENTS_FOLDER_PATH/Helpers"
mkdir -p "$dest"
cp "$CARGO_TARGET_DIR/release/rgb-studio" "$dest/rgb-studio"
cargo build --manifest-path pocket/Cargo.toml --release --locked --offline -p rgb-pocket-ffi --bin studio-compare
cp "$CARGO_TARGET_DIR/release/studio-compare" "$dest/studio-compare"
# A trusted source for the optional, separately reviewed missing guard dependencies.
resources="$TARGET_BUILD_DIR/$CONTENTS_FOLDER_PATH/Resources"
mkdir -p "$resources"
cp examples/pressure-plate-rom/templates/guards/src/game.rs "$resources/guard-template.rs"
