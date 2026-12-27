#!/bin/sh
# Run only from a trusted source checkout with the reviewed offline Linux kit.
set -eu
umask 077
context=$(mktemp -d)
trap 'rm -rf "$context"' EXIT
kit=${1:?Linux sm83 installation}
archive="$kit/downloads/sm83-linux-amd64.tar.gz"
digest=$(jq -r '."x86_64-unknown-linux-gnu".sha256' reference/prebuilt.json)
printf '%s  %s\n' "$digest" "$archive" | shasum -a 256 -c - >&2
cp "$archive" "$context/sm83.tar.gz"
base=sha256:06c8f48d863d4a47ed68922c38e18f17dfba884dda81c0903364d9c9eff44ea2
packager=3260d46bb58264b47f4d69cceb982336bcd65a4c6282c1c7b06b92999042d9a3
test "$(docker image inspect --format '{{.Id}}' rgb-p10-setup:local)" = "$base" || { echo "Preview base differs from verified image" >&2; exit 1; }
cp "$kit/packager/bin/cargo-gb" "$context/cargo-gb"
printf '%s  %s\n' "$digest" "$context/sm83.tar.gz" "$packager" "$context/cargo-gb" | shasum -a 256 -c - >&2
printf 'base=%s compiler=%s packager=%s\n' "$base" "$digest" "$packager" >&2
cp tools/studio/preview/Dockerfile tools/studio/preview/guest.py tools/game_inspection.py "$context/"
cargo vendor --offline --locked --manifest-path examples/pressure-plate-rom/Cargo.toml "$context/vendor" > "$context/host.toml"
sed 's|^directory = .*|directory = "/opt/vendor"|' "$context/host.toml" > "$context/config.toml"
rm "$context/host.toml"
chmod -R a+rX "$context/vendor"
chmod 755 "$context/cargo-gb"
chmod 644 "$context"/*.py "$context/config.toml"
shasum -a 256 "$context"/Dockerfile "$context"/*.py "$context"/config.toml >&2
docker build --network none --platform linux/amd64 --pull=false -t rgb-studio-preview:local "$context" >&2
test "$(docker image inspect --format '{{.Id}}' rgb-p10-setup:local)" = "$base"
docker image inspect --format '{{.Id}}' rgb-studio-preview:local
