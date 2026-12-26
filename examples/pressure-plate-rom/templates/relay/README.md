# Beacon Shift

Ten decks stand between the dock and a dark lighthouse. The eight lamps along the top show your circuit. The bottom row shows the pattern the next lift needs. Restore power and get the keeper's lens to the crown.

Run `rgb play`. Walk onto a relay and press **A** to flip its lamps. Try the two relays on the dock's horizontal cable, then press **A** on the east lift. Some switches flip more than one lamp. Watch which lights change. Use **A** to talk to a keeper, collect a cell or advance a scene. **B** skips a conversation or resets this deck to its entry state. Sentries patrol three cells and reset the deck on contact. **Select** checkpoints the game. **Start** starts a new run. A new run only replaces a checkpoint when you save.

In RGB Pocket, the arrow keys move, X is A, Z is B, Space is Select and Return is Start. Linux setup includes PyBoy. For independent verification on macOS run `rgb setup --pyboy`. Use `rgb test --compare` on either platform. Test, record and debug sessions use fresh battery memory.

## Build another deck

1. Run `rgb edit` in the game directory. Run `rgb dev` in a second terminal to play saved changes.
2. Add a room and set its spawn on clear floor. Paint walls with tile 1 or 7. The outside wall stays closed. Each room is 20 by 18 cells.
3. Choose **door**, click **Place…**, then a clear square. Set the destination. Place a return door in the other room. Each door goes to its destination's spawn. Redirect incoming doors before deleting a room.
4. Place a switch and pick which lamps it toggles. Select the exit door and set its required on and off lamps. The bottom rail shows the first gated exit in object order. Untested lamps appear as wall tiles.
5. Select **Save world**. This checks the whole world and atomically replaces `assets/studio.json`. If the file changed elsewhere, reconcile your edits before reloading. The Rust compiler produces `tiles.bin`, `cells.bin` and `objects.bin`. Edit the JSON or the artwork in Studio, never those generated files.

The first room is the starting room. The compiler accepts 1–12 rooms and up to eight objects per room. The fixed ROM bank is 16 KiB, so a large world with extensive dialogue may need fewer rooms. Room order determines save IDs. Bump the version passed to `screen.open_save` in `src/lib.rs` when changing the meaning of stored rooms, coordinates or flags.

## Objects and dialogue

All eight lamp flags travel with you. A requirement succeeds if every selected lamp is on. Doors and beacons can also require lamps to be off.

| Object | Action on success |
| --- | --- |
| Switch | Flips the selected lights |
| Pickup | Turns on its lights and shows the collected tile |
| NPC | Grants lights, which can act as quest flags |
| Door | Enters a named room |
| Enemy | Patrols two clear cells to the right and back automatically |
| Beacon | Ends the run |

For example, the Lens keeper tests lamps one and two, grants lamp six and plays two pages of dialogue. The Crown door checks for the granted light. Inspect both objects in the editor to see the quest. Use **On success** or **If locked** to show different dialogue. Insert `|` between pages to pause the action for a short sequence. Each page fits two 16-character rows. Use uppercase letters, spaces and `. ! ? - :`. The whole game has room for 64 pages, subject to the linked ROM size. Keep the room settings in `assets/studio.json` and the action rules in `src/game.rs`.

## Draw and animate

Choose **Pixel art** and pick a tile, sprite or glyph. Choose one of four shades, then click or drag. Arrow keys and Space also work on the canvas. Tiles 0–31 are backgrounds and objects. An object's second tile follows its first. Tiles 18 and 19 draw the lamp display. Sprite white is transparent. Tiles 32–35 animate the engineer and 36–37 animate sentries. Set the hero frame count and ticks per frame while watching the preview. Tiles 40–71 supply the dialogue font.

## Reproduce a bug

- Run `rgb record crossing`. Play to the interesting point, pause, add a checkpoint, then save. Each checkpoint records all published fields and the 160×144 image. The final frame is included on save. Use a fresh scenario name. Existing tests and references are preserved.
- Run `rgb test tests/crossing.json` to replay it. Inspect `target/tests/crossing/` if a check fails. Run `rgb test` for the tutorial, the ten-deck route and your own scenarios. The reference dock and victory screens are in `tests/golden/`.
- Run `rgb debug`. Choose **column**, enter **3**, hold Right and click **Step 10**. The debugger pauses as soon as the published column reaches three. Inspect registers and a 64-byte window starting at any hex address through FFC0. Live values come from `src/inspect_fields.rs`. The debugger uses completed pictures in the RGB Pocket core. The recorder runs the Pocket core in ticks of up to 70,224 cycles, including display-off time. The PyBoy test runner checks the recorded state and pictures independently.
- Run `rgb build` for a production cartridge and performance summary. `rgb stats --frames 300 --json` samples a fresh production build after two startup frames. Static work RAM excludes stack use. The lowest sampled stack pointer is a frame-boundary observation. Peak sprite and scanline counts depend on the route. Use the debugger to measure active play, including transitions that keep the LCD off.

Each browser command opens a private local URL. Use `--no-open` to print it instead. Keep it private and press Ctrl-C in the terminal to end the session.

## Source and notices

The game, original art and RGB crates use the MIT license in this project. Cargo fetches the pinned Rust-GB runtime separately. See `LICENSES/` for runtime, core and compiler notices. Keep generated cartridges local while startup logo redistribution is unresolved. PyBoy 2.9.0 is a separate LGPL-3.0-only test dependency.
