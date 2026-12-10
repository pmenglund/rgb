#!/bin/sh
# Keep all path dependencies in the workspace so Cargo hashes stay path independent.
set -eu
example=$1
dir=$2
case "$example" in native-rom|vm-rom|demo-rom|bench-rom|pressure-plate-rom) ;; *) exit 2 ;; esac
src="examples/$example"
mkdir -p "$dir/$src" "$dir/crates"
cp -R crates/rgb-hal crates/rgb-target "$dir/crates/"
if [ "$example" = pressure-plate-rom ]; then
    cp -R "$src/assets" "$dir/$src/"
else
    cp -R crates/rgb-vm "$dir/crates/"
    if [ "$example" != native-rom ]; then
        # Even a no-op host build script changes the pilot ROM layout.
        # Disable only the native bank linker in this disposable workspace.
        awk '{ print } $0 == "[package]" { print "build = false" }' \
            crates/rgb-vm/Cargo.toml > "$dir/crates/rgb-vm/Cargo.toml"
    fi
fi
cp -R "$src/src" "$src/header.toml" "$dir/$src/"
sed '/^\[workspace\]/,$d' "$src/Cargo.toml" > "$dir/$src/Cargo.toml"
cat > "$dir/Cargo.toml" <<TOML
[workspace]
resolver = "2"
members = ["crates/*", "$src"]
TOML
sed -n '/^\[profile.release\]/,$p' "$src/Cargo.toml" >> "$dir/Cargo.toml"
cp "$src/Cargo.lock" "$dir/Cargo.lock"
if [ "$example" = demo-rom ]; then
    mkdir -p "$dir/demo" "$dir/tools"
    cp "$src/build.rs" "$dir/$src/"
    cp demo/room.json "$dir/demo/"
    cp tools/room-assets.py "$dir/tools/"
fi

if [ "${3-}" = named ]; then
    [ "$example" = pressure-plate-rom ] || exit 2
    cp -R crates/rgb-inspect "$dir/crates/"
    cp "$src/inspect-objects.json" "$dir/$src/"
    python3 -B tools/generate-inspection.py "$dir/$src" "$dir"
fi
