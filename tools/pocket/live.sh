#!/bin/sh
# The runner owns this fresh directory. Only the final invocation reads stdin.
set -eu
work=${2:?supply the absolute Pocket scratch directory}
case "$work" in /*) ;; *) exit 2 ;; esac
revision=${RGB_POCKET_REVISION:-$(git rev-parse HEAD)}
fixtures="$work/builds/pocket/fixtures"
bin="$work/out/target/release"
container() {
    docker run --rm --platform linux/amd64 --pull=never --read-only --cap-drop ALL \
        --security-opt no-new-privileges --user "$(id -u):$(id -g)" \
        --tmpfs /tmp:exec,mode=1777 --workdir /rgb "$@"
}
case "${1:-}" in
    prepare)
        mkdir "$work/client"
        curl -fsSL --max-time 180 -o "$work/client/codex.tar.gz" \
            https://github.com/openai/codex/releases/download/rust-v0.174.0/codex-x86_64-unknown-linux-musl.tar.gz
        (
            cd "$work/client"
            echo 'f724403204e9c42ce4d4f7d4a3de15b1d7aadb267cd0dd86e1f8d6e6da54aca1  codex.tar.gz' | sha256sum -c -
            tar -xzf codex.tar.gz codex-x86_64-unknown-linux-musl
            mv codex-x86_64-unknown-linux-musl codex
        )
        container --network none -v "$PWD:/rgb:ro" -v "$work/cache:/cache" -v "$work/out:/out" \
            -e CARGO_HOME=/cache -e CARGO_TARGET_DIR=/out/target rgb-pocket-host \
            cargo build --offline --locked --release --manifest-path pocket/Cargo.toml \
                --bin rgb-pocket-mcp --bin rgb-pocket-replay
        ;;
    test|run)
        out="$work/$1"
        mkdir "$out"
        mode=$1
        set -- -v "$work/client/codex:/client/codex:ro" \
            -v "$bin/rgb-pocket-mcp:/bin/rgb-pocket-mcp:ro" \
            -v "$bin/rgb-pocket-replay:/bin/rgb-pocket-replay:ro" \
            -v "$fixtures/inspection:/fixtures/inspection:ro" -v "$out:/out" \
            -v "$PWD/tools/pocket/live.py:/rgb/tools/pocket/live.py:ro" \
            -v "$PWD/tools/pocket/evidence.py:/rgb/tools/pocket/evidence.py:ro" \
            -v "$PWD/compatibility/rgb-pocket:/rgb/compatibility/rgb-pocket:ro" \
            -v "$PWD/docs/journal/P02/replay.json:/rgb/docs/journal/P02/replay.json:ro" \
            -v "$PWD/examples/pressure-plate-rom/src/art.rs:/rgb/examples/pressure-plate-rom/src/art.rs:ro"
        if test "$mode" = test; then
            container --network none "$@" -v "$PWD/tools/pocket/test-live.py:/rgb/tools/pocket/test-live.py:ro" \
                rgb-pocket-host python3 -B tools/pocket/test-live.py /client/codex /bin/rgb-pocket-mcp \
                    /fixtures /out "$revision"
        else
            container -i "$@" -e RGB_POCKET_REVISION="$revision" rgb-pocket-host python3 -B tools/pocket/live.py run
        fi
        ;;
    *) echo "Expected prepare, test or run." >&2; exit 2 ;;
esac
