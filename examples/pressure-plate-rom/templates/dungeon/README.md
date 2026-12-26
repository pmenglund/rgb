# Ember Vault

Run `rgb play` or `./play`. Head west from the hall. Watch the bat cross the central aisle and move as it flies away. Pick up the key, then return east through the hall. The key opens the vault. Walk onto the chest and press **A** to win. Press **Start** after winning to restart.

A hit sends you to the crypt entrance or back to the key if you have it. Press **Select** to save the room, exact position, key, unlocked door, hits and best score. Listen for the save chirp. The bat restarts its patrol when you resume. Victory saves automatically. Start after victory clears the quest and keeps your record. Hold **B** to count the keys along the top edge. A perfect run scores nine. Each hit costs one point down to a minimum of one.

Use the same player to resume. RGB Pocket keeps a private battery file per ROM digest, so a changed build can start fresh. PyBoy writes an 8 KiB `.gb.ram` beside the game in `target/` on exit. Back it up before cleaning that directory. Tests always start fresh. The cartridge uses MBC5 and an 8 KiB battery-backed RAM bank.

## Change the game

Run `rgb edit` and select a room. Choose **Edit pixels** to draw a background tile, hero or bat frame. **Save artwork** updates the PNG separately from the map. Choose a tile to paint or fill, or choose the hero, key, bat or chest and click a destination. Keep routes to the arches and spawns clear. Leave room for the bat to fly down eight cells and the hero to stand right of the chest. **Save room** updates one JSON file. Use `rgb dev` in a second terminal for live preview. Run `rgb build` for a production cartridge and `rgb load --dry-run` to preview it offline.

- In `src/game.rs`, try changing the bat's speed or the walk animation's ticks. The two sprites occupy slots 0 and 1. White is transparent in the sprite strip. Frame 0 of the hero is tile 32 and the bat starts at tile 34.
- Paint opaque 8×8 tiles in a single row. Use 32 background tiles in `assets/tiles.png` and eight sprite tiles in `assets/sprites.png`. RGB converts them to four shades and regenerates `assets/tiles.bin` and `assets/cells.bin` on build. Object coordinates compile to `assets/objects.bin` in the order pinned by `assets/save-layout.json`. The four names are `hero`, `bat`, `key` and `chest`. Keep these names in sync with the constants in `src/game.rs`.
- Each entry in `assets/world.json` is a room name or an array with the room name followed by its required object names. The room name identifies a file in `assets/rooms/` without the extension. Reorder this list freely in the editor’s room list. The original order in `assets/save-layout.json` assigns permanent IDs starting at zero. Removing or renaming a room requires an explicit layout change. Migrate affected saves with `open_save_migrating` before reassigning IDs. A wall over a saved position can prevent restoring that checkpoint. Use 1–32 unique names with ASCII letters, digits, hyphens or underscores. Keep the room count, map array and IDs in `src/game.rs` in sync.
- Each map contains 18 rows of 20 characters. Use 0–9 and a–v for tiles 0–31. Tiles 1 and 7 block movement and must enclose the room. Keep exits and spawns walkable. Moving an arch also means updating its trigger and destination in Rust.

## Use the SDK

The generated game includes `crates/rgb-game`. The cart needs no heap. `Screen::new` owns the display and uploads tiles. `draw_room` replaces a whole map with the LCD off. Use `draw_tile` for smaller changes. Call `sprite(slot, Some(actor))` to place or update a persistent object or pass `None` to hide it. The display has 40 slots and can show up to ten objects per scanline. `present` flushes the writes and samples input. A batch holds 16 writes and a large update can span multiple frames.

`Input::held` handles continuous actions. `pressed` fires once per press. `Point` uses top-left pixel coordinates and `Cell` uses zero-based tile coordinates. `move_by` checks an 8×8 footprint one pixel at a time. `Scene::enter` checks the trigger under the sprite's center and the destination spawn before changing rooms. Keep inventory in the game so a room load leaves it intact.

Use `screen.play(Effect { period: 1900, volume: 10, decay: 1 })` for a short pulse. Channel two takes a period from 0 to 2047, volume from 0 to 15 and a fade step from 1 to 7 in units of 1/64 second. New effects replace the current one. The adapter sets master volume and routes the channel to both speakers.

Open one save file at startup with `let (mut file, data) = screen.open_save(1);`. Use `screen.save(&mut file, payload)` to write six game-defined bytes. Bump the version for an incompatible layout. Two alternating records at RAM offsets 0 and 16 store the generation, version, payload and checksum. The marker is written last so an interrupted update leaves the prior checkpoint usable.

## Test a route

Run `rgb test`. The smoke test tries the locked door, wins and restarts. The ambush test checks the entrance respawn before pickup. The patrol test crosses early and checks that a hit preserves the key.

Each JSON file in `tests/` starts at the first inspected frame. Each step holds its buttons for the given frame count. Omit buttons to release them. End an assertion on a stable frame after the room loads. State names come from `src/inspect_fields.rs` and `game_update`.

```json
[{"frames":4,"expect":{"room_id":0},"expect_screenshot":"hall","screenshot":"arrival"}]
```

This compares all 160×144 RGB pixels with `tests/golden/hall.png` and saves a separate capture. See `target/tests/<script>/` for captures, the actual frame on failure and a red overlay of differing pixels on mismatch. Review changes to reference art by hand. Keep the original until you know why the image changed.

## Source and notices

The game and bundled RGB crates use the MIT license in your generated project’s `LICENSE` file. Cargo fetches the [pinned Rust-GB runtime](https://github.com/zlfn/rust-gb/tree/1f4c0856e13ec4d71f801899e0c64f78cd94e924) separately. The linked runtime, Rust core and compiler builtins retain their notices. Build the cartridge for local play. Rights to redistribute the logo in the pinned startup header remain unresolved. You can find the notices in your game’s `LICENSES/` directory.

The PyBoy launcher uses the separately installed PyBoy 2.9.0 (LGPL-3.0-only). [PyBoy framebuffer API](https://docs.pyboy.dk/api/screen.html)
