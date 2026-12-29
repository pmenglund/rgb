#!/bin/sh
# SPDX-License-Identifier: MIT
# Offline. The target and VM checks are explicit because they require separate kits.
set -eu
export CARGO_NET_OFFLINE=true
cargo fmt --manifest-path tools/studio/Cargo.toml --check
cargo clippy --manifest-path tools/studio/Cargo.toml --locked --offline --all-targets -- -D warnings
cargo test --manifest-path tools/studio/Cargo.toml --locked --offline
cargo test --manifest-path tools/rom/Cargo.toml --locked --offline --lib studio::
cargo test --manifest-path tools/rom/Cargo.toml --locked --offline --test audio
cargo test --manifest-path tools/studio/Cargo.toml --locked --offline --release --bin rgb-studio audio::transport::last_window -- --ignored --exact
python3 -B tools/test-inspection-contract.py
cargo test --manifest-path pocket/Cargo.toml --locked --offline -p rgb-pocket-ffi --bin studio-compare
if test "$(uname -s)" = Darwin; then
    build="$PWD/target/verify-studio"
    mkdir -p "$build"
    export CLANG_MODULE_CACHE_PATH="$build/cache" SWIFTPM_MODULECACHE_OVERRIDE="$build/cache"
    swift test --package-path apps/StudioKit --scratch-path "$build/kit"
    swiftc -parse-as-library apps/StudioKit/Sources/StudioKit/Selection.swift \
        apps/StudioKit/Sources/StudioKit/Handoff.swift apps/RGBStudio/RGBStudio/Transaction.swift \
        tools/studio/Crash.swift -o "$build/recover"
    "$build/recover"
    if test -n "${RGB_STUDIO_TARGET_CLI:-}"; then
        export TEST_RUNNER_STUDIO_TEST_CLI="$RGB_STUDIO_TARGET_CLI"
    fi
    results=$(mktemp -d "$build/tests.XXXXXXXX")
    xcodebuild -quiet -project apps/RGBStudio/RGBStudio.xcodeproj -scheme RGBStudio \
        -derivedDataPath "${RGB_STUDIO_DERIVED:-$build/Xcode}" \
        -destination "platform=macOS,arch=$(uname -m)" CODE_SIGNING_ALLOWED=NO \
        -resultBundlePath "$results/Studio.xcresult" test || {
        status=$?
        # Quiet builds only print method names. Include the failing assertions in CI.
        xcrun xcresulttool get test-results summary --path "$results/Studio.xcresult" || :
        # Only show the current test host's faulting symbols on disposable runners.
        if test "${GITHUB_ACTIONS:-}" = true; then
            python3 -B - "$results" <<'PYTHON' || :
import json, pathlib, sys
start = pathlib.Path(sys.argv[1]).stat().st_birthtime
reports = pathlib.Path.home() / "Library/Logs/DiagnosticReports"
for report in reports.glob("RGBStudio-*.ips"):
    if report.stat().st_mtime < start:
        continue
    with report.open() as data:
        data.readline()  # incident metadata
        crash = json.load(data)
    for thread in crash.get("threads", []):
        if thread.get("triggered"):
            for frame in thread.get("frames", [])[:48]:
                print(frame.get("symbol", "<unknown>")[:180], frame.get("sourceLine", ""))
PYTHON
        fi
        exit "$status"
    }
    rm -r "$results"
fi
if test -n "${RGB_STUDIO_TARGET_CLI:-}"; then
    python3 -B tools/studio/crowd.py "$RGB_STUDIO_TARGET_CLI"
    python3 -B tools/studio/scenarios.py "$RGB_STUDIO_TARGET_CLI"
fi
if test -n "${RGB_STUDIO_DOORS:-}"; then
    cargo build --manifest-path pocket/Cargo.toml --locked --offline -p rgb-pocket-ffi --bin studio-compare
    cargo test --manifest-path pocket/Cargo.toml --locked --offline -p rgb-pocket-ffi --bin studio-compare -- --ignored --exact tests::nonempty_initial_save
    python3 -B tools/studio/compare_test.py "$RGB_STUDIO_DOORS"
fi
