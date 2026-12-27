# Your first Rust Game Boy game

Walk onto the square switch and the barred door opens. The game rules are in [src/game.rs](src/game.rs). This folder contains the source, original room artwork and both RGB hardware crates. You can move this folder after creation.

## Build and play

Run `rgb setup` once, then `rgb doctor` to check the compiler, packager and player. If you use the checkout launcher, run `tools/rgb setup` and `tools/rgb doctor` from the RGB checkout that created this game. See the setup section in that checkout’s README for prerequisites.

- **macOS** — The launcher opens RGB Pocket. To select another build, set `RGB_POCKET_APP` to the absolute path of `RGBPocket.app`. Run `rgb setup --pyboy` once to enable `./play --pyboy` for an independent check.
- **Linux** — Setup includes the pinned PyBoy environment.

New Rust launchers check `RGB_CLI`, then `~/.local/bin/rgb`, then PATH. Use `./play --test` for gameplay tests. The command discovers the tools under `~/.local/share/rgb/sm83` and checks them against this project’s `reference/rust-target.json`. No shell exports are needed. You can still use an existing pinned toolchain on PATH.

From this directory, run the following commands to build and play.

```sh
rgb build
rgb play
```

You can also run `./play --build-only` and `./play` directly. Each production build saves a ROM in `target/cartridge/`. Older projects without `rgb.toml` use `target/cartridge.gb`. Run `rgb load --dry-run` to check it offline or `rgb load` to preview it and confirm a cartridge write. Play and inspection leave this copy alone, so remember to rebuild after edits. Keep `.rgb-project` when moving this directory.

Use the arrow keys. Release each direction before pressing it again.

In the original game, press **Right, Down** to open the door. Press **Up, Right, Right, Right** to pass through.

## Project settings

For a game created with `rgb new my-game`, edit `rgb.toml` and run `rgb build`.

```toml
[game]
name = "my-game"
title = "MY GAME"
output = "my-game"
target = "dmg"
```

- `name` sets the Rust package name. Moving the folder leaves it unchanged.
- `title` sets the cartridge header. Use 1–15 printable ASCII characters. The generated title uses the first 15 characters of the uppercased package name with spaces for separators.
- `output` sets the production filename without the extension, here `target/cartridge/my-game.gb`. Both `name` and `output` start with a lowercase letter and allow up to 64 lowercase letters, digits, underscores or hyphens.
- `target` sets the hardware flag and extension. Use `dmg` for Game Boy (`.gb`), `hybrid` for both models (`.gbc`) or `cgb` for Game Boy Color only (`.gbc`). This changes the header. You implement any color features in your game.

Build and play update the package name in `Cargo.toml` and the title and color flag in `header.toml` from these settings. The inspection ROM uses the package name. Only a production build updates `target/cartridge/build.json`. If you edit the settings or replace the saved ROM, `rgb load` asks for a fresh build.

## Inspect game state with Codex

Close the game and run `rgb play --inspect` or `./play --inspect`. Ask Codex “Where is the player, and does the door look the way the game thinks it should?”

- **RGB Pocket** — Choose **Game → Copy Session Path** and attach the read-only MCP observer described in `pocket/mcp/README.md` in the RGB checkout. The `game` object contains `player_x`, `player_y`, `door_open` and `game_update`. The observer can also see the screen in ordinary play. You only need to grant control for input.
- **PyBoy** — Use `./play --pyboy --inspect` to select this mode explicitly. From the game directory, `./tools/rgb-emulator --inspect` saves a PNG and prints its path with the matching game state and emulator frame. In either PyBoy mode, `./tools/rgb-emulator --screen` locates the live PNG. Closing the window ends sharing.

The game publishes the state for the completed display frame. Its next update can already be queued for the following scanout. A one-byte selector commits the finished snapshot in work RAM. The host reads those bytes and the completed display between emulator ticks. The inspection cartridge and its ROM-specific field layout are saved together in `target/inspection/`. A plain `./play --build-only` creates the regular cartridge without the snapshot. [Game publisher](src/inspection.rs)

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
