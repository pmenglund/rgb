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
        cp tools/pocket/prepare-target.sh tools/pocket/export_toolchain.py "$mount/tools/pocket/"
        mkdir -p "$mount/tools/rom/src"
        cp tools/rom/Cargo.toml tools/rom/Cargo.lock "$mount/tools/rom/"
        touch "$mount/tools/rom/src/lib.rs"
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
        # Resolve the exact signed package lists expected by both dpkg checks.
        awk '
            /^RUN apt-get update/ {
                print "RUN sed -i \"s|http://deb.debian.org/|https://snapshot.debian.org/archive/|g; /^URIs:/s|.*|&/20261209T000000Z/|\" /etc/apt/sources.list.d/debian.sources"
                sub(/apt-get update/, "apt-get -o Acquire::Check-Valid-Until=false update")
                count++
            }
            { print }
            END { if (count != 2) exit 1 }
        ' tools/pocket/Dockerfile > "$work/image/tools/pocket/Dockerfile"
        for stage in host target; do
            docker build --platform linux/amd64 --target "$stage" -t "rgb-pocket-$stage" \
                -f "$work/image/tools/pocket/Dockerfile" "$work/image"
        done
        run -v "$work/cache:/cache" -e CARGO_HOME=/cache rgb-pocket-host \
            cargo fetch --locked --manifest-path pocket/Cargo.toml
        run -v "$work/tools:/tools" rgb-pocket-target cargo fetch --locked --manifest-path tools/rom/Cargo.toml
        mkdir "$work/wheels"
        cp tools/emulator-requirements.txt "$mount/tools/"
        run -v "$work/wheels:/wheels" rgb-pocket-host python3 -m pip download --no-cache-dir \
            --require-hashes --only-binary=:all: -d /wheels -r tools/emulator-requirements.txt
        RGB_POCKET_COMPAT="$work/public" sh tools/pocket/prepare-compat.sh public-only
        if [ -n "${3:-}" ]; then
            # Keep the restored compiler out of the networked dependency build.
            run -v "$work/tools:/tools" rgb-pocket-target sh tools/pocket/prepare-target.sh dependencies
            python3 -B tools/pocket/compiler_cache.py restore "$3" "$work/tools/rust-z80"
        else
            # Keep the cold build on a Linux filesystem, even on Docker Desktop.
            run -v /bootstrap -v "$work/tools:/tools" rgb-pocket-target sh tools/pocket/prepare-target.sh
        fi
        ;;
    fixtures)
        mount=$source_dir
        run --network none -v "$work/tools:/tools:ro" -v "$work/builds:/builds" \
            -e CARGO_NET_OFFLINE=true rgb-pocket-target sh -ec '
                export PATH="/tools/rust-z80/build/x86_64-unknown-linux-gnu/stage1/bin:/tools/packager/bin:$PATH"
                sh tools/pocket/build-fixtures.sh /builds/pocket
                python3 -B tools/pocket/build-diagnostics.py /builds/diagnostics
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
    compatibility)
        mount=$source_dir
        test -d "$work/builds/diagnostics" && test ! -L "$work/builds/diagnostics" || exit 1
        # Build only the probe from the candidate. Run the reviewed oracle
        # and expected results in a fresh container without the source/cache.
        run --network none -v "$work/cache:/cache" -v "$work/out:/out" \
            -e CARGO_HOME=/cache -e CARGO_NET_OFFLINE=true -e CARGO_TARGET_DIR=/out/target \
            rgb-pocket-host cargo build --offline --locked --release \
                --manifest-path pocket/Cargo.toml --bin rgb-pocket-compat
        mount=$PWD
        mkdir "$work/comparison"
        run --network none -v "$work/out:/candidate:ro" -v "$work/comparison:/results" \
            -v "$work/public:/compat:ro" -v "$work/builds/diagnostics:/diagnostics:ro" \
            -v "$work/wheels:/wheels:ro" -e RGB_POCKET_DIAGNOSTICS=/diagnostics \
            rgb-pocket-host sh -ec '
                python3 -B tools/pocket/test-hardware.py /diagnostics
                python3 -m venv /tmp/emu
                /tmp/emu/bin/pip install --no-index --find-links=/wheels --require-hashes \
                    --only-binary=:all: -r tools/emulator-requirements.txt
                /tmp/emu/bin/python -B tools/pocket/compare-public.py \
                    /candidate/target/release/rgb-pocket-compat /compat /results
            '
        ;;
    evidence)
        # Verify in another container with a read-only view after all writers exit.
        status=${3:?supply check exit status}
        comparison=${4:?supply compatibility outcome}
        set -- "$work"/out/scripted.*/share
        test "$#" = 1 && test -d "$1" && test ! -L "$1" && test ! -L "$(dirname "$1")" || exit 1
        # A failed scripted check or probe build can precede dashboard creation.
        mkdir -p "$work/comparison"
        test ! -L "$work/comparison" || exit 1
        mkdir "$work/verified"
        run --network none -e RGB_POCKET_CI=1 -v "$1:/evidence:ro" -e RGB_POCKET_REVISION="$revision" \
            -v "$work/comparison:/comparison:ro" -v "$work/verified:/verified" rgb-pocket-host \
            python3 -B tools/pocket/evidence.py select /evidence "$status" "$comparison" /verified /comparison
        ;;
    *) echo "Expected prepare, fixtures, verify, compatibility or evidence." >&2; exit 2 ;;
esac
