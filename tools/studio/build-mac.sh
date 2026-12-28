#!/bin/sh
# SPDX-License-Identifier: MIT
# Build a matched local pair. Neither installed RGB nor the user's games are replaced.
set -eu
umask 077
cd "$(dirname "$0")/../.."
out=${1:?supply a new absolute output directory}
case "$out" in /*) ;; *) echo 'Expected an absolute path' >&2; exit 1 ;; esac
test "$(uname -s)" = Darwin
test ! -e "$out"
work=$(mktemp -d "$(dirname "$out")/.rgb-studio.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
work=$(cd "$work" && pwd -P)
pair="$work/pair"
mkdir "$pair"
export CARGO_NET_OFFLINE=true
derived=${RGB_STUDIO_DERIVED:-"$work/derived"}
for app in RGBPocket RGBStudio; do
    xcodebuild -quiet -project "apps/$app/$app.xcodeproj" -scheme "$app" -configuration Release \
        -destination "platform=macOS,arch=$(uname -m)" -derivedDataPath "$derived" \
        CODE_SIGNING_ALLOWED=NO ENABLE_DEBUG_DYLIB=NO build
    ditto "$derived/Build/Products/Release/$app.app" "$pair/$app.app"
    mkdir -p "$pair/$app.app/Contents/Resources"
done
for app in RGBPocket RGBStudio; do
    peer=RGBStudio
    if test "$app" = RGBStudio; then peer=RGBPocket; fi
    binary="$pair/$peer.app/Contents/MacOS/$peer"
    test -x "$binary"
    shasum -a 256 "$binary" | awk '{print $1}' >"$pair/$app.app/Contents/Resources/peer.sha256"
done
if test -n "${RGB_STUDIO_IMAGE:-}"; then
    grep -Eq '^sha256:[a-f0-9]{64}$' "$RGB_STUDIO_IMAGE"
    cp "$RGB_STUDIO_IMAGE" "$pair/RGBStudio.app/Contents/Resources/preview-image.txt"
fi
cargo build --manifest-path tools/native/Cargo.toml --locked --offline --release
# Installer advice would refer to the temporary staging directory.
tools/native/target/release/rgb install --prefix "$pair/Tools" >/dev/null
test -x "$pair/RGBStudio.app/Contents/Helpers/rgb-studio"
test -x "$pair/RGBStudio.app/Contents/Helpers/studio-compare"
# Move the private installation as a unit and rebase its managed CLI symlink.
target=$(readlink "$pair/Tools/bin/rgb")
case "$target" in
    "$pair/Tools/share/rgb/"*) ln -sfn "../share/rgb/${target#"$pair/Tools/share/rgb/"}" "$pair/Tools/bin/rgb" ;;
esac
test -x "$pair/Tools/bin/rgb"
test ! -e "$out"
mv "$pair" "$out"
"$out/Tools/bin/rgb" --help >/dev/null
printf 'Installed %s\n' "$out/RGBStudio.app"
printf 'Native CLI %s\n' "$out/Tools/bin/rgb"
