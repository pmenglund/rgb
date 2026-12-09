# P05 · When the logic and the screen disagree

Pressure Plate’s Rust rules decide whether its door is open. Its renderer separately updates the tile on screen. This step will ask Codex to read both after the player steps on the switch. The deliberately broken build will omit only the door redraw. [Plan](plan.md)

The inspection build writes a game-update counter, the two player coordinates and the door latch into the inactive half of an 11-byte work RAM object. A one-byte store selects that half after the VBlank writes. It contains the internal values for the completed display frame. The values just submitted to the LCD belong to the next scanout. The packager resolves the object in the linked ELF and records its address, field definitions and cartridge SHA-256. The emulator checks the digest before reading state.

In a newly generated project, run `./play --inspect`. From the same project, `./tools/rgb-emulator --inspect` returns the fields and a saved PNG. Each live PNG embeds its metadata as it is rendered. The command copies that one file so Codex can inspect the same pixels even after the user moves. Game updates and emulator frames have separate counters.

The control and a disposable game with the door redraw skipped received Right and Down. Both placed the player at `(7, 9)` and published `door_open=true`. The reader waited for further game updates and completed display frames. The control showed the open aperture. The faulty build retained the barred tile. The entire rest of the screen matched the original open-door replay. The pixel check used the original starting and open-door images as its visual references. [Control state](control/observation.json) · [Control image](control/on-plate.png) · [Skipped-redraw state](skipped-redraw/observation.json) · [Skipped-redraw image](skipped-redraw/on-plate.png)

Run `cargo xtask verify-game-state` from RGB with the [pinned SM83 and PyBoy tools](../T01/BUILD.md) to reproduce the experiment. The checker rejected a descriptor paired with the other ROM. Uninspected play reproduced P02’s production SHA-256 and 20-checkpoint replay. The P03 starter, P04 screen reader, Apple Silicon workspace and offline Linux workspace checks passed. The target compiler was rustc 1.101.0-nightly (`09f857042`), with Cargo 1.100.1 and PyBoy 2.9.0.

Both reviewers spotted a transition the initial test could miss. In a per-tick trace of the first implementation, the control reported an open latch on emulator frame 136 while the LCD still showed the previous closed frame. Its door pixels opened on frame 137. The publisher now commits the player and latch values for the completed scanout. A separate replay checks every tick from the input to the first published open flag. On tick 131 of the scripted replay the control already showed the open door, and the deliberately faulty cartridge still showed bars. The live reader checks its first open capture as well as a later one.

A fresh Codex QA reviewer received two unlabeled PNGs and their internal values. Before seeing the source, case names or test conclusions, the reviewer identified A as barred and B as open. A was the faulty build. Both reported `door_open=true`. After the timing fix the final recorded captures were pixel-identical to those classified in the blind test.

The full target experiment now runs in `cargo xtask verify-starter`. Foundation CI’s `cargo xtask verify` checks the active-slot read, 16-bit counter rollover and archived frame/metadata pairs using the host toolchain. The target compilation and both PyBoy playthroughs were exercised locally with the pinned tools.

Architecture and QA verified the completed-scanout fix and first-frame assertions. QA also verified the host CI contract and required starter regression. Both reviews closed without outstanding milestone findings.

Local verification closed at 2026-12-08T22:27:10Z. Elapsed time was 847 seconds. Active time was unavailable. Cloud and physical Chromatic verification are pending. [Usage record](token-usage.json)

## Manual Pressure Plate playtest · December 9, 2026

The player used the keyboard in a generated starter running `./play --inspect` in PyBoy 2.9.0. At startup and at three stops during play, Codex read the player position and door latch with `./tools/rgb-emulator --inspect` and checked the doorway in the returned image. Each linked PNG contains the state for that same frame and the ROM hash of the [P05 control](control/observation.json).

| Capture | Emulator frame | Player tile | Door latch | What the player could see |
| --- | ---: | --- | --- | --- |
| [Start](manual-playtest/start.png) | 196 | (6, 8) | Closed | Bars blocked the doorway at (9, 8). |
| [On the plate](manual-playtest/on-plate.png) | 2190 | (7, 9) | Open | Stepping on the plate opened the passage. |
| [Off the plate](manual-playtest/off-plate.png) | 5872 | (7, 11) | Open | The passage stayed open two tiles below the plate. |
| [Through the door](manual-playtest/through-door.png) | 7582 | (11, 8) | Open | The player reached the far side, two tiles to the right of the doorway. |

The manual emulator playtest passed. Codex could tell the player where they stood, whether the door had stayed open, and whether they had made it through. Physical Chromatic verification remains deferred. Token usage for this follow-up is unavailable and excluded from the December 8 subtotal.
