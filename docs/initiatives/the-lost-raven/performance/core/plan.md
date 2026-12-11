# Core CPU

Reduce the cost of LCD rendering and clocking on both Game Boy models. Preserve machine cycle boundaries, interrupts, pixels and stereo samples. Compare against `16e97fe6e9ca454988bbd3c360cf53a18161bac7` using the same ROMs and input recordings. The [parent plan](../plan.md) covers session history and the native app.

## Progress

- [x] Collect the control measurements and profile the core.
- [x] Process LCD events at mode and line boundaries, including the early LY reset and partial machine cycles after speed changes.
- [x] Read a tile row once per visible span, cache the 64 RGB colors on palette writes and resolve visible objects in priority order.
- [x] Skip oscillator work between channel edges and decode the timer input mask when the game writes TAC.
- [x] Compare gameplay, clock events, audio and pixels on both models.

## Decisions and findings

The live profile pointed to the LCD. The first experiment reduced median CPU time on the six-rune route by 25%. In a second sample, variable-width pixel loops still accounted for 336 samples at the top of the stack. A fixed eight-pixel loop for complete tiles lets the compiler use constant shifts. A separate loop handles clipped tiles at the scroll and window edges. The color cache costs 192 bytes. Each scanline now tracks one priority byte per pixel instead of copying the background RGB and keeping a separate winner array.

The audio chip now tracks the earliest oscillator deadline and checks sample cadence independently. Retriggering can bring a deadline forward. DMG wave RAM reads account for time since the last oscillator update. A separate function for emitting each sample gave no consistent speedup, so the mixer call stayed in the clock path.

## Measurements

Built both cores with `rustc --edition=2021 -O` on arm64 macOS 27.2.1, Rust 1.100.1. Only the four core files differed from the archive. Each row reports median process CPU time across five fresh processes per build, alternating order and draining stereo audio. The timing runs excluded frame hashing.

| Workload | Control | Updated | Reduction |
| --- | ---: | ---: | ---: |
| Lost Raven, first 3,000 six-rune ticks plus startup | 1.542 s | 0.893 s | 42.1% |
| Lantern Room, 3,000 frames | 1.268 s | 0.743 s | 41.4% |

Separate verification runs hashed every frame's RGB bytes, stereo samples, registers and cycle count. Both builds matched over all 15,879 Lost Raven frames and 3,000 Lantern Room frames. The 17 game state bytes matched the recording at every quest tick. The DMG fixture needed more than eight LCD-off intervals at startup, so the local harness allowed up to 1,024 intervals for both builds.

The randomized comparison matched 128 scenes per model with seed `0xbac45e12`, including LCD status, LY and interrupt requests at each tick. Two million audio and timer ticks per model matched with seed `0x10a407d1`. The host blocked the first process sample in the sandbox. The approved retry profiled only the benchmark child.

## Reproduction and scope

Use `cargo test --offline --locked -p rgb-emulator` and `cargo clippy --offline --locked -p rgb-emulator --all-targets -- -D warnings`. The local run passed 56 tests and skipped the existing external instruction-vector test. Rustfmt and the whitespace check passed. Reproduce the integrated benchmark using the [RP11 journal](../../../../journal/RP11/PROGRESS.md).

Local experiment files under `target/rp11/core/` include `build`, `bench.rs`, `compare.py`, `before-after.json`, both `.check` reports, `scenes`, `clocks` and `profile.sample`. With those files and the original merge archive present, run `bash target/rp11/core/build before`, `bash target/rp11/core/build after` and `python3 target/rp11/core/compare.py before after`. These results measure the standalone emulator. They exclude session snapshots, window presentation and physical hardware.

The experiment started at 2026-12-11 03:50:01 UTC and ended at 03:58:10 UTC, 489 seconds elapsed. Active time and token use were unavailable. No human intervention or new upstream logic was needed.
