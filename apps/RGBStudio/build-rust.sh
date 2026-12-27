#!/bin/sh
set -eu
cd "$SRCROOT/../.."
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"
export CARGO_TARGET_DIR="$PROJECT_TEMP_DIR/studio-rust"
cargo build --manifest-path tools/studio/Cargo.toml --release --locked --offline --bin rgb-studio
dest="$TARGET_BUILD_DIR/$CONTENTS_FOLDER_PATH/Helpers"
mkdir -p "$dest"
cp "$CARGO_TARGET_DIR/release/rgb-studio" "$dest/rgb-studio"
