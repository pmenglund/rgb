# Mac presentation

Isolate the screen from controls and skip redundant presentation work. Preserve every distinct picture, native scaling, audio and input. Measure an isolated native display workload before and after. Run native tests and record results here.

## Measurement plan

Started at 2026-12-11 03:49:53 UTC on 16e97fe6e9ca454988bbd3c360cf53a18161bac7. The hypothesis is that publishing every CGImage to the console model invalidates the eight native key surfaces and the enclosure. Keep the source frame and control state exact. Compare release Swift builds against the same archived Rust library, ROM, input masks and ten-second history. Drive every picture through the app’s normal refresh path at 60 requests per second in an isolated background window without changing an existing game. Use a title sequence and a scrolling section of the six-rune route. Record process CPU and peak resident bytes across fresh processes. Reject a run if frame identity, RGB data or input differs. The benchmark steps the emulation explicitly so output from the test window remains silent. The native suite covers the audio and replay paths.

## Design

Only the screen observes `LCDPicture`. It reuses the last sRGB image when all 69,120 bytes match. Every new frame still updates the frame number, input and status, and follows the original audio path. Opening or closing a game and starting or leaving a replay clear the cached picture. The integer scaling and nearest-neighbor Canvas code are unchanged.

## Reproduce

Use a Mac with an active graphical login, the [Pocket dependencies](../../../../../apps/RGBPocket/README.md) and the [game toolchain](../../../../../examples/lost-raven-rom/README.md). Run from the repository root. The benchmark is a separate entry point that builds with both versions of the console. Generate the cartridge with `cargo xtask lost-raven` or use the identical local ROM. The route generator writes 18 bytes per game tick. Use the first byte of each record after 83 blank startup frames. For the static screen release all buttons while the game is paused.

```sh
set -eu
out="$PWD/target/rp11/mac"
mkdir -p "$out/base"
git archive 16e97fe apps/RGBPocket crates/rgb-emulator pocket Cargo.toml Cargo.lock \
  reference/rgb-pocket.json | tar -x -C "$out/base"
rustc --edition=2021 -O examples/lost-raven-rom/tests/routes.rs -o "$out/routes"
"$out/routes" "$out"
python3 - "$out" <<'PY'
from pathlib import Path
import sys
out = Path(sys.argv[1])
masks = bytes(83) + (out / 'six.route').read_bytes()[:18 * 900:18]
(out / 'title.bin').write_bytes(bytes(1000))
(out / 'paused.bin').write_bytes(masks[:156] + bytes(900))
(out / 'buttons.bin').write_bytes(masks)
PY
(cd "$out/base" && cargo build --locked --offline --release \
  --manifest-path pocket/Cargo.toml -p rgb-pocket-ffi)
CARGO_TARGET_DIR="$out/integrated-rust" cargo build --locked --offline --release \
  --manifest-path pocket/Cargo.toml -p rgb-pocket-ffi
build_presentation() {
  xcrun swiftc -parse-as-library -O -module-name RGBPocket -D POCKET_EXERCISE \
    -module-cache-path "$out/modules" -import-objc-header "$out/base/pocket/ffi/include/RGBPocket.h" \
    "$1"/RGBPocket/*.swift apps/RGBPocket/Tests/Presentation.swift \
    "$2/release/librgb_pocket_ffi.a" -framework Security -o "$out/$3"
}
build_presentation "$out/base/apps/RGBPocket" "$out/base/pocket/target" control
build_presentation apps/RGBPocket "$out/base/pocket/target" leaf
build_presentation apps/RGBPocket "$out/integrated-rust" integrated
rom=target/lost-raven/lost-raven.gbc
mkdir -p "$out/evidence"
for name in control leaf integrated; do
  for trial in 1 2 3; do
    "$out/$name" "$rom" "$out/title.bin"   90 120 title
    "$out/$name" "$rom" "$out/paused.bin" 165 120 paused
    "$out/$name" "$rom" "$out/buttons.bin" 180 600 scroll
  done > "$out/evidence/$name.jsonl"
done
```

## Results

Each cell gives median process CPU seconds and peak RSS in MiB across three fresh processes. The host ran macOS 27.2.1 on arm64 with Xcode 27.2, Swift 6.4.2 and Rust 1.100.1. Swift used `-O`. The middle column links the exact same archived Rust library as the control. The last column includes the session and core improvements.

| Workload | Control | Screen change | Integrated |
| --- | ---: | ---: | ---: |
| Title, 120 frames | 0.511 s / 65.17 | 0.145 s / 64.72 | 0.109 s / 58.06 |
| Game paused, 120 frames | 0.433 s / 61.47 | 0.132 s / 60.88 | 0.057 s / 57.47 |
| Scrolling, 600 frames | 2.097 s / 109.81 | 0.892 s / 108.11 | 0.762 s / 66.92 |

Before independent review, the screen change reduced median scrolling CPU by 57.5% and peak RSS by 1.6%. The combined change reduced those measures by 63.7% and 39.1%. Peak memory for the whole Mac process missed the 50% target. Scrolling CPU ranged from 1.568 to 2.460 seconds in the control, 0.878 to 1.699 with the screen change and 0.690 to 0.777 integrated. Timing includes the emulator, frame hashing and app presentation in a 400 × 680 background window. It excludes audible playback and other processes such as WindowServer. Peak RSS includes startup.

Every trial matched the input and frame counters. SHA-256 over the CGImage provider bytes matched for each workload across all builds. The control created an image on every frame. Both new builds created 60 on the title, zero during the static pause and 579 while scrolling. The ROM SHA-256 was `e5f1a5863121febd98a69d7e029f7c14724bfa0f52a3ec48634aa28867be7f78`. The commands above reproduced all three measured button files byte for byte. Local machine-readable results are in `target/rp11/mac/summary.json` and `target/rp11/mac/evidence/*.jsonl`.

The RGBPocket scheme passed nine tests with both Rust versions. The suite checks pixel scaling, accessible button names, control handoff, fault handling, history, stereo audio and the replay tail. The new test verifies that identical bytes reuse the image, a one-byte change replaces it, clearing resets it and the console receives no picture notifications. Xcode reported a thread priority warning during synchronous cartridge operations. After architecture review the console also observes cartridge changes directly. A tenth test covers those notifications, and all ten tests passed on the reviewed build. Swift formatting lint added no warnings relative to the control. The existing preview stayed open. To repeat the integrated test with the prepared Lantern Room fixture, run

```sh
TEST_RUNNER_RGB_POCKET_FIXTURES="$PWD/target/rgb-pocket/fixtures" \
  xcodebuild -project apps/RGBPocket/RGBPocket.xcodeproj -scheme RGBPocket \
  -destination 'platform=macOS' -derivedDataPath "$PWD/target/rp11/mac/IntegratedTests" \
  CODE_SIGNING_ALLOWED=NO test
```

The reviewed build repeated all nine measurements with identical image digests. Its median scrolling CPU was 0.872 seconds and peak RSS was 66.7 MiB. The [run log](../../../../journal/RP11/PROGRESS.md) includes the individual CPU times.

The original experiment finished 2026-12-11 04:00:15 UTC after 622 seconds. Active work time and token usage are unavailable. No human intervention or publication.
