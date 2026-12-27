#!/bin/sh
# SPDX-License-Identifier: MIT
# Offline. The target and VM checks are explicit because they require separate kits.
set -eu
export CARGO_NET_OFFLINE=true
cargo fmt --manifest-path tools/studio/Cargo.toml --check
cargo clippy --manifest-path tools/studio/Cargo.toml --locked --offline --all-targets -- -D warnings
cargo test --manifest-path tools/studio/Cargo.toml --locked --offline
cargo test --manifest-path tools/rom/Cargo.toml --locked --offline --lib studio::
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
    xcodebuild -quiet -project apps/RGBStudio/RGBStudio.xcodeproj -scheme RGBStudio \
        -derivedDataPath "${RGB_STUDIO_DERIVED:-$build/Xcode}" \
        -destination "platform=macOS,arch=$(uname -m)" CODE_SIGNING_ALLOWED=NO test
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
