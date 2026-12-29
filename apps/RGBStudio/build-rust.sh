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
mkdir -p "$resources/objects-compiler/src/bin"
cp examples/pressure-plate-rom/templates/objects/src/game.rs "$resources/objects-game.rs"
sed '/^pub mod audio;$/d' crates/rgb-game/src/lib.rs > "$resources/objects-display.rs"
cp examples/pressure-plate-rom/templates/objects/src/interaction.rs "$resources/audio-interaction.rs"
for file in Cargo.toml Cargo.lock src/lib.rs src/metasprite.rs src/objects.rs src/audio.rs src/studio.rs src/assets.rs src/identity.rs src/project.rs src/bin/inspect.rs; do
    cp "tools/rom/$file" "$resources/objects-compiler/$file"
done
cp tools/rom-tool "$resources/objects-compiler/rom-tool"
for file in rules interaction; do
    cp "examples/pressure-plate-rom/templates/relay-rules/src/$file.rs" "$resources/starter-$file.rs"
done
# Data-only reference inputs for checking the supported Relay build graph.
ref="$resources/relay-build"
mkdir -p "$ref/host"
cp examples/pressure-plate-rom/Cargo.toml "$ref/"
cp examples/pressure-plate-rom/templates/dungeon/Cargo.lock "$ref/"
cp examples/pressure-plate-rom/templates/relay-rules/host/Cargo.toml "$ref/host/"
cp examples/pressure-plate-rom/templates/relay-rules/host/Cargo.lock "$ref/host/"
for crate in rgb-hal rgb-inspect rgb-target rgb-game; do
    mkdir -p "$ref/crates/$crate"
    cp "crates/$crate/Cargo.toml" "$ref/crates/$crate/"
done
kit="$resources/audio-kit"
mkdir -p "$kit/src" "$kit/assets" "$kit/crates/rgb-game/src"
for file in game inspect_fields interaction lib soundtrack; do
    cp "examples/pressure-plate-rom/templates/objects/src/$file.rs" "$kit/src/"
done
cp examples/pressure-plate-rom/templates/objects/assets/audio.json "$kit/assets/"
cp crates/rgb-game/src/lib.rs crates/rgb-game/src/audio.rs "$kit/crates/rgb-game/src/"
