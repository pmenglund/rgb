# Your first Rust Game Boy game

Walk onto the square switch and the barred door opens. The game rules are in [src/game.rs](src/game.rs). This folder contains the source, original room artwork and both RGB hardware crates. You can move this folder after creation.

## Build and play

Install the pinned SM83 Rust compiler and `cargo-gb`. Follow `docs/journal/T01/BUILD.md` in the RGB checkout that created this game, including the PATH export. [Toolchain setup at the pilot revision](https://github.com/pmenglund/rgb/blob/c4374cdba4cd87fee966485c384011e7e3880a5c/docs/journal/T01/BUILD.md)

- **macOS** — Build and run RGB Pocket once following `apps/RGBPocket/README.md` in RGB. The launcher opens a new instance of the registered app. To choose a particular build, set `RGB_POCKET_APP` to the full path of `RGBPocket.app`. Inspection also needs Python 3 and the SM83 LLVM tools.
- **Linux** — Follow the PyBoy setup in the same toolchain guide and set `RGB_EMULATOR_PYTHON` to the emulator environment’s Python. On macOS you can use that setup with `./play --pyboy` for an independent check.

Cargo resolves the pinned Rust-GB runtime from the included lockfile. With a new dependency cache, run `cargo fetch --locked` once while online.

Run the following command from this directory to build and play.

```sh
./play
```

To build the cartridge on its own, run `cargo gb build`. The ROM is `target/pressure-plate.gb`. Use the arrow keys. Release each direction before pressing it again.

In the original game, press **Right, Down** to open the door. Press **Up, Right, Right, Right** to pass through.

## Inspect game state with Codex

Close the game and run `./play --inspect`. Ask Codex “Where is the player, and does the door look the way the game thinks it should?”

- **RGB Pocket** — Choose **Game → Copy Session Path** and attach the read-only MCP observer described in `pocket/mcp/README.md` in the RGB checkout. The `game` object contains `player_x`, `player_y`, `door_open` and `game_update`. The observer can also see the screen in ordinary play. You only need to grant control for input.
- **PyBoy** — Use `./play --pyboy --inspect` to select this mode explicitly. From the game directory, `./tools/rgb-emulator --inspect` saves a PNG and prints its path with the matching game state and emulator frame. In either PyBoy mode, `./tools/rgb-emulator --screen` locates the live PNG. Closing the window ends sharing.

The game publishes the state for the completed display frame. Its next update can already be queued for the following scanout. A one-byte selector commits the finished snapshot in work RAM. The host reads those bytes and the completed display between emulator ticks. The inspection cartridge and its ROM-specific field layout are saved together in `target/inspection/`. A plain `cargo gb build` creates the regular cartridge without the snapshot. [Game publisher](src/inspection.rs)

### Ask about your own game rules

For a key that the player keeps, add `pub has_key: bool` to `Room` in [src/game.rs](src/game.rs), initialize it to `false` in `Room::new`, and set it to `true` when the player reaches the pickup tile. For example, after `self.player = next;` add `if next == (7, 8) { self.has_key = true; }`.

Add one line inside the field list in [src/inspect_fields.rs](src/inspect_fields.rs):

```rust
    has_key: bool = room.has_key,
```

Close the game, run `./play --inspect`, and ask “Do I have the key?” Press Right to pick it up. Press Left to return to the start and ask again. The room looks the same as at startup, and the game now reports `has_key=true`. The list accepts `bool`, `u8`, and `u16` values. RGB derives the field names and offsets when it packages the cartridge.

## Make your first change

In [src/game.rs](src/game.rs), move the switch one tile up by changing this line:

```rust
pub const PLATE: Cell = (7, 9);
```

to:

```rust
pub const PLATE: Cell = (7, 8);
```

Close the emulator and run `./play` again. From the start, **Right** now opens the door. Three more Right presses take you through it. To change where the door appears, move `DOOR` to an interior tile. Its column is the dividing wall. Keep the switch on an open interior tile on the player's side.

## Source and notices

The game and bundled RGB crates use the MIT license in your generated project’s `LICENSE` file. Cargo fetches the [pinned Rust-GB runtime](https://github.com/zlfn/rust-gb/tree/1f4c0856e13ec4d71f801899e0c64f78cd94e924) separately. The linked runtime, Rust core and compiler builtins retain their notices. Build the cartridge for local play. Rights to redistribute the logo in the pinned startup header remain unresolved. You can find the notices in your game’s `LICENSES/` directory.

The PyBoy launcher uses the separately installed PyBoy 2.9.0 (LGPL-3.0-only). [PyBoy framebuffer API](https://docs.pyboy.dk/api/screen.html)
