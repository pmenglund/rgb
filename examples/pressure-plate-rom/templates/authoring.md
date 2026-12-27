# Edit your game

Run `rgb edit` to paint the room in your browser. Save with **Save room**. Choose **Edit pixels** for the selected tile or choose Player from the list. **Save artwork** updates the PNG independently.
Run `rgb dev` in another terminal to rebuild and restart the player when you save. Press Ctrl-C to stop.
Use `rgb play` for a single run. Run `rgb build` and `rgb load --dry-run` to preview the production cartridge offline.

- Edit `assets/rooms/start.json`. Each of the 18 rows contains 20 tile numbers. Use 1 or 7 for solid walls and the border. Use 0 or 3 through 6 for walkable ground. Keep the starting position clear.
- Edit `assets/tiles.png` as eight 8×8 tiles in a row, numbered from zero. Tile 2 comes from the separate 8×8 `assets/player.png`. Save opaque PNGs. RGB rounds brightness to white, light gray, dark gray or black. The player occupies a background tile.
- Builds regenerate `assets/cells.bin` and `assets/tiles.bin`. Edit the PNGs and JSON instead of the generated files.
- Run `rgb test` or `rgb test tests/smoke.json`. Each script starts after the first inspected frame. Each step holds exactly the listed buttons for the specified frame count. Omit buttons to release them all. Use up, down, left, right, a, b, start or select. Assertions use the fields in `src/inspect_fields.rs` and `game_update`. Screenshots and failure frames go under `target/tests/`.

## Check the screen

Add `"screenshot":"arrival"` to a step with an assertion. Review the captured PNG under `target/tests/<script>/`. To accept it, copy it into `tests/golden/arrival.png`, then add `"expect_screenshot":"arrival"` to the step. You can keep either or both fields. A picture comparison counts as an assertion by itself.

Use a simple name of 1–64 letters, digits, hyphens or underscores without the extension. RGB compares every RGB pixel in an opaque 160×144 PNG, ignoring metadata. A mismatch reports the count and first coordinate, saves the actual frame with state in `failure.png` and highlights differences in `diff.png`. The runner never updates references.
