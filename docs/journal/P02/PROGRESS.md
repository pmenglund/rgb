# P02 · Pressure Plate

This second game uses a plate that latches when stepped on. The door stays open so the player can leave the plate and cross the room. The production cartridge will supply the gameplay evidence. [Plan](plan.md)

The player rule in `Room::move_player` opens the door when the player enters the plate cell. The same Boolean controls collision and appearance, so the doorway stays passable after the player steps away. The new Rust game reuses the pilot’s room art, Cargo target setup and DMG controller/display adapter. Its own gate and switch have distinct open and closed artwork. [Editable rules](../../../examples/pressure-plate-rom/src/game.rs) · [Play instructions](../../../examples/pressure-plate-rom/README.md)

The first production ROM booted on emulator frame 91. The replay uses D-pad input and checks the entire visible tile map and completed screen at 20 checkpoints. It tries the closed door before pressing the plate, crosses the opened doorway and tries the adjacent wall and a pillar. [Controller route and pixel hashes](replay.json) · [Player beyond the door](through-door.png)

Two clean target builds produced the same 32 KiB ROM. A disposable build with the door-opening assignment disabled failed the replay at plate activation. The pinned Mac and Linux PyBoy 2.9.0 emulators produced identical checkpoint records and screenshot bytes for the production ROM. Run `cargo xtask verify-pressure-plate` with the [pinned tools](../T01/BUILD.md) to reproduce the builds and fault control.

The separate Lantern game still matched C on all 66 frames. The game, interpreter and budget reports matched V04 byte for byte, including the two outstanding interpreter budget failures. [Integration measurements](../I02/replay-and-benchmarks.json)

QA identified an untested pillar collision in the new native movement code. The final route attempts to walk into a pillar, and a second disposable ROM removes that collision. Both faulty builds were rejected at the intended checkpoint. The 20-checkpoint replay and screen capture matched on Mac and Linux, and the offline Linux Cargo CI check passed.

Local verification closed at 2026-12-08T16:34:07Z. Elapsed time was 660 seconds. Active time was unavailable. Cloud and physical Chromatic verification are pending. [Usage record](token-usage.json)
