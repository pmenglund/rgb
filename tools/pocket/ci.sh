#!/bin/sh
# Run from a clean Linux checkout with a fresh, absolute scratch path outside it.
set -eu
work=${2:?supply a scratch path}
case "$work" in /*) ;; *) exit 2 ;; esac
# CI invokes this script from a separate, reviewed tools tree. The PR tree
# is only mounted into offline containers. Locally both default to this checkout.
source_dir=${RGB_POCKET_SOURCE:-$PWD}
revision=${RGB_POCKET_REVISION:-$(git -C "$source_dir" rev-parse HEAD)}
mount=$PWD
run() {
    docker run --rm --platform linux/amd64 --pull=never --read-only --cap-drop ALL \
        --security-opt no-new-privileges --user "$(id -u):$(id -g)" \
        --tmpfs /tmp:exec,mode=1777 -v "$mount:/rgb:ro" "$@"
}
case "${1:-}" in
    inputs)
        mkdir "$work"
        # Cargo fetch only needs dependency metadata. Synthesize empty target
        # files so even third-party build scripts cannot read the project.
        mount="$work/inputs"
        mkdir -p "$mount/tools/pocket" "$mount/reference" "$mount/pocket"
        cp reference/rust-target.json "$mount/reference/"
        cp tools/build-sm83-toolchain.sh "$mount/tools/"
        cp tools/pocket/prepare-target.sh "$mount/tools/pocket/"
        cp pocket/Cargo.toml pocket/Cargo.lock "$mount/pocket/"
        for package in pocket/ffi pocket/session pocket/mcp crates/rgb-emulator crates/rgb-hal \
            crates/rgb-target crates/rgb-vm examples/demo-rom examples/pressure-plate-rom; do
            mkdir -p "$mount/$package/src"
            cp "$package/Cargo.toml" "$mount/$package/"
            touch "$mount/$package/src/lib.rs"
        done
        for package in examples/demo-rom examples/pressure-plate-rom; do
            cp "$package/Cargo.lock" "$mount/$package/"
        done
        ;;
    prepare)
        sh "$0" inputs "$work"
        mount="$work/inputs"
        mkdir -p "$work/image/tools/pocket" "$work/tools" "$work/cache" "$work/builds" "$work/out"
        cp tools/pocket/Dockerfile tools/pocket/contract-requirements.txt "$work/image/tools/pocket"
        for stage in host target; do
            docker build --platform linux/amd64 --target "$stage" -t "rgb-pocket-$stage" \
                -f "$work/image/tools/pocket/Dockerfile" "$work/image"
        done
        run -v "$work/cache:/cache" -e CARGO_HOME=/cache rgb-pocket-host \
            cargo fetch --locked --manifest-path pocket/Cargo.toml
        run -v "$work/tools:/tools" rgb-pocket-target sh tools/pocket/prepare-target.sh
        ;;
    fixtures)
        mount=$source_dir
        run --network none -v "$work/tools:/tools" -v "$work/builds:/builds" \
            -e CARGO_NET_OFFLINE=true rgb-pocket-target sh -ec '
                export PATH="/tools/rust-z80/build/x86_64-unknown-linux-gnu/stage1/bin:/tools/packager/bin:$PATH"
                sh tools/pocket/build-fixtures.sh /builds/pocket
            '
        ;;
    verify)
        mount=$source_dir
        test -d "$work/builds/pocket/fixtures" && test ! -L "$work/builds/pocket" \
            && test ! -L "$work/builds/pocket/fixtures" || exit 1
        run --network none -v "$work/cache:/cache" -v "$work/out:/out" \
            -v "$work/builds/pocket/fixtures:/fixtures:ro" \
            -e RGB_POCKET_REVISION="$revision" -e CARGO_NET_OFFLINE=true \
            -e CARGO_HOME=/cache -e CARGO_TARGET_DIR=/out/target -e RGB_POCKET_FIXTURES=/fixtures \
            -e RGB_POCKET_EVIDENCE=/out rgb-pocket-host cargo xtask verify-pocket
        ;;
    evidence)
        # Verify in another container with a read-only view after all writers exit.
        status=${3:?supply check exit status}
        set -- "$work"/out/scripted.*/share
        test "$#" = 1 && test -d "$1" && test ! -L "$1" && test ! -L "$(dirname "$1")" || exit 1
        run --network none -e RGB_POCKET_CI=1 -v "$1:/evidence:ro" -e RGB_POCKET_REVISION="$revision" \
            rgb-pocket-host python3 -B tools/pocket/evidence.py verify /evidence "$status"
        test ! -e "$work/verified" && test ! -L "$work/verified" || exit 1
        mv "$1" "$work/verified"
        ;;
    *) echo "Expected prepare, fixtures, verify or evidence." >&2; exit 2 ;;
esac
