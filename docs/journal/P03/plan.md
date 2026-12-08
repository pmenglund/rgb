# P03 · A Rust game in a fresh directory

Started 2026-12-08T18:48:32Z UTC from `a953833`. A developer should be able to create a game from Pressure Plate, move the switch in Rust, rebuild with Cargo and walk through the door in an emulator. The pinned SM83 toolchain, Cargo packager and emulator are installed separately.

- [x] Export the P02 Rust sources, original room assets, local hardware crates, lockfile and notices into a standalone Cargo project. Create it safely without overwriting an existing game.
- [x] Build in a fresh directory with `cargo gb build`, replay the default game, edit the switch location and rebuild. Use real controller input to prove the old tile is inert and the new one opens the door. Exercise the Cargo emulator launcher and save both ROM identities and the edited screen.
- [x] Recheck the existing P02 replay and relevant Cargo regressions. Review the project-creation and first-game instructions and commit locally.
