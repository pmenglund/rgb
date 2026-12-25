# Ember Vault

Run `rgb play` or `./play`. Head west from the hall. Watch the bat cross the central aisle and move as it flies away. Pick up the key, then return east through the hall. The key opens the vault. Walk onto the chest and press **A** to win. Press **Start** after winning to restart.

A hit sends you to the crypt entrance or back to the key if you have it. Your inventory and the unlocked door survive room changes until you restart or power off.

## Change the game

Use `rgb dev` while editing. Run `rgb build` for a production cartridge and `rgb load --dry-run` to preview it offline.

- In `src/game.rs`, try changing the bat's speed or the walk animation's ticks. The two sprites occupy slots 0 and 1. White is transparent in the sprite strip. Frame 0 of the hero is tile 32 and the bat starts at tile 34.
- Paint opaque 8×8 tiles in a single row. Use 32 background tiles in `assets/tiles.png` and eight sprite tiles in `assets/sprites.png`. RGB converts them to four shades and regenerates `assets/tiles.bin` and `assets/cells.bin` on build.
- Each entry in `assets/world.json` names a file in `assets/rooms/` without the extension. The order assigns room IDs starting at zero. Use 1–32 unique names with ASCII letters, digits, hyphens or underscores. Keep the room count, map array and IDs in `src/game.rs` in sync.
- Each map contains 18 rows of 20 characters. Use 0–9 and a–v for tiles 0–31. Tiles 1 and 7 block movement and must enclose the room. Keep exits and spawns walkable. Moving an arch also means updating its trigger and destination in Rust.

## Use the SDK

The generated game includes `crates/rgb-game`. The cart needs no heap. `Screen::new` owns the display and uploads tiles. `draw_room` replaces a whole map with the LCD off. Use `draw_tile` for smaller changes. Call `sprite(slot, Some(actor))` to place or update a persistent object or pass `None` to hide it. The display has 40 slots and can show up to ten objects per scanline. `present` flushes the writes and samples input. A batch holds 16 writes and a large update can span multiple frames.

`Input::held` handles continuous actions. `pressed` fires once per press. `Point` uses top-left pixel coordinates and `Cell` uses zero-based tile coordinates. `move_by` checks an 8×8 footprint one pixel at a time. `Scene::enter` checks the trigger under the sprite's center and the destination spawn before changing rooms. Keep inventory in the game so a room load leaves it intact.

## Test a route

Run `rgb setup --pyboy` once, then `rgb test`. The smoke test tries the locked door, wins and restarts. The ambush test checks the entrance respawn before pickup. The patrol test crosses early and checks that a hit preserves the key.

Each JSON file in `tests/` starts at the first inspected frame. Each step holds its buttons for the given frame count. Omit buttons to release them. End an assertion on a stable frame after the room loads. State names come from `src/inspect_fields.rs` and `game_update`.

```json
[{"frames":4,"expect":{"room_id":0},"expect_screenshot":"hall","screenshot":"arrival"}]
```

This compares all 160×144 RGB pixels with `tests/golden/hall.png` and saves a separate capture. See `target/tests/<script>/` for captures, the actual frame on failure and a red overlay of differing pixels on mismatch. Review changes to reference art by hand. Keep the original until you know why the image changed.

## Source and notices

The game and bundled RGB crates use the MIT license in your generated project’s `LICENSE` file. Cargo fetches the [pinned Rust-GB runtime](https://github.com/zlfn/rust-gb/tree/1f4c0856e13ec4d71f801899e0c64f78cd94e924) separately. The linked runtime, Rust core and compiler builtins retain their notices. Build the cartridge for local play. Rights to redistribute the logo in the pinned startup header remain unresolved. You can find the notices in your game’s `LICENSES/` directory.

The PyBoy launcher uses the separately installed PyBoy 2.9.0 (LGPL-3.0-only). [PyBoy framebuffer API](https://docs.pyboy.dk/api/screen.html)
