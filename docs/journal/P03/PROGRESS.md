# P03 · Rust starter project

Started at 18:48:32 UTC on December 8, 2026, from `a953833`. The first edit moves the pressure plate one tile closer to the player. [Plan](plan.md)

Run `cargo xtask new-game ../my-game` in RGB to create a game with its own Cargo manifest, locked dependencies, editable rules, room art and hardware crates. In the generated directory, `cargo gb build` produces a 32 KiB cartridge. The README explains how to run PyBoy and change the switch. [Starter guide](../../../examples/pressure-plate-rom/starter-guide.md) · [Toolchain setup](../T01/BUILD.md)

The verification created a project in an empty temporary directory outside RGB, moved it to a different path with spaces, checked its local dependency paths and built offline with the installed toolchain and cached crates. The original cartridge matched P02 byte for byte and repeated all 20 controller checkpoints. A second creation attempt at the occupied destination rejected the request and preserved every file, including a hand-edited source file and separate design notes.

The test then edited one constant in `src/game.rs`, moving the switch from `(7, 9)` to `(7, 8)`. From the same directory, `cargo gb run` rebuilt the game and passed the cartridge to headless PyBoy 2.9.0. At the old switch the door stayed closed. One Right press from the starting square opened it, and three more Right presses took the player through. The replay checked the displayed pixels at nine checkpoints. Both builds preserved the lockfile. [Controller replay and ROM digests](starter-test.json) · [Edited game after crossing](changed-game.png)

Run `cargo xtask verify-starter` from RGB to repeat this test with the [pinned compiler, packager and emulator](../../../reference/rust-target.json). The starter ships the original tiles and map as game-local assets. The P02 verifier regenerates both from the original room description and compares their bytes before checking the original game.

The original P02 replay and its two deliberately faulty cartridges behaved as expected. Lantern Room matched C across 66 frames. The VM benchmark and viability commands reproduced the existing copy and stack budget failures. The offline workspace verification passed on Apple Silicon and Linux x86-64.

QA requested a retry over a hand-edited game so a destructive overwrite could be detected. The test now compares every file before and after the rejected retry. UX review prompted a permanent link to the toolchain setup, separate command forms in help and concise errors for invalid input.

Local verification closed at 2026-12-08T19:43:02Z. Elapsed time was 3270 seconds. Active time was unavailable. Cloud and physical Chromatic verification are pending. [Usage record](token-usage.json)
