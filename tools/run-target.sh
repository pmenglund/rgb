#!/bin/sh
set -eu
host_path=$PATH
. ./tools/target-env.sh
# These comparisons need the emulator but use the host compiler for Rust.
case "$2" in
    tools/verify-oracle.sh|tools/verify-generated.sh|tools/verify-benchmark.sh)
        export PATH="$host_path" ;;
esac
exec "$@"
