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
cp "$kit/packager/bin/cargo-gb" "$context/cargo-gb"
cp tools/studio/preview/Dockerfile tools/studio/preview/guest.py tools/game_inspection.py "$context/"
cargo vendor --offline --locked --manifest-path examples/pressure-plate-rom/Cargo.toml "$context/vendor" > "$context/host.toml"
sed 's|^directory = .*|directory = "/opt/vendor"|' "$context/host.toml" > "$context/config.toml"
rm "$context/host.toml"
chmod -R a+rX "$context/vendor"
chmod 755 "$context/cargo-gb"
chmod 644 "$context"/*.py "$context/config.toml"
docker build --network none --platform linux/amd64 --pull=false -t rgb-studio-preview:local "$context" >&2
docker image inspect --format '{{.Id}}' rgb-studio-preview:local
