#!/bin/sh
# Run only from the reviewed PR tools or the verified main checkout.
# Drop the read token before any builds.
set -eu
work=${1:?supply an absolute scratch path}
archive=
if [ -n "${GH_TOKEN:-}" ] && [ "$(python3 -B tools/pocket/compiler_cache.py key)" = \
        "$(jq -er .inputs_sha256 reference/pocket-compiler.json)" ]; then
    download=$(mktemp -d "$RUNNER_TEMP/sm83.XXXXXXXX")
    if gh release download pocket-sm83-linux-09f8570-v1 --repo pmenglund/rgb \
            --pattern sm83-linux-amd64.tar.gz --dir "$download"; then
        archive="$download/sm83-linux-amd64.tar.gz"
    fi
fi
unset GH_TOKEN
if [ -z "$archive" ]; then
    echo "No matching compiler archive available. Building Rust and LLVM from source."
fi
exec sh tools/pocket/ci.sh prepare "$work" "$archive"
