# P05 · Inspect Pressure Plate’s internal state

Started 2026-12-08T22:13:03Z from `5870ee3`. The pinned SM83 compiler, cargo-gb, llvm-nm and PyBoy 2.9.0 are already available locally. A Rust-authored snapshot should let Codex distinguish a door logic fault from a missing redraw.

- [x] Add an opt-in inspection build to the generated game. Publish the player coordinates, door latch and game update to work RAM and bind the host layout to the built ROM.
- [x] Return a stable PNG and the named state from one emulator boundary. Preserve the existing screen reader and production cartridge.
- [x] Drive a normal game and a disposable missing-redraw build through identical inputs. Compare actual door pixels, examine the captures in Codex, run the starter and workspace regressions, review and commit locally.
