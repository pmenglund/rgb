# P02 · A pressure plate opens a door

Started 2026-12-08T16:23:07Z at `5c774c5`. A player should meet a closed door, open it by stepping on a marked tile and cross into the other half of the room. The door stays open after the player leaves the plate. This lets a single player reach it.

- [x] Build a separate native Rust cartridge using the existing room art, input and display adapter. Keep the game rule in editable Rust and provide a Cargo build command.
- [x] Replay the production cartridge with controller input. Check the closed door, latched state, open doorway, player positions and actual screen. Repeat a clean build and prove that a broken plate fails the replay.
- [x] Recheck the original lantern replay and VM benchmarks, record ROM hashes, review and commit locally. Physical hardware is deferred.
