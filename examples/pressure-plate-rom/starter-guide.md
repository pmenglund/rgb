# Your first Rust Game Boy game

Walk onto the square switch and the barred door opens. The game rules are in [src/game.rs](src/game.rs). This folder contains the source, original room artwork and both RGB hardware crates. You can move this folder after creation.

## Build and play

Install the pinned SM83 Rust compiler, `cargo-gb` and PyBoy once. Follow `docs/journal/T01/BUILD.md` from the RGB checkout that created this game, including its shell exports. [Toolchain setup at the pilot revision](https://github.com/pmenglund/rgb/blob/c4374cdba4cd87fee966485c384011e7e3880a5c/docs/journal/T01/BUILD.md)

Cargo resolves the pinned Rust-GB runtime from the included lockfile. With a new dependency cache, run `cargo fetch --locked` once while online.

From this directory:

```sh
cargo gb build
EMULATOR="$(dirname "$RGB_EMULATOR_PYTHON")/pyboy" cargo gb run
```

The cartridge is `target/pressure-plate.gb`. The second command opens PyBoy using the environment from the setup guide. If PyBoy is already on your PATH, `EMULATOR=pyboy cargo gb run` also works. You can also open the cartridge in your DMG emulator. Use the arrow keys in PyBoy. Release each direction before pressing it again.

In the original game, press **Right, Down** to open the door. Press **Up, Right, Right, Right** to pass through.

## Make your first change

In [src/game.rs](src/game.rs), move the switch one tile up by changing this line:

```rust
pub const PLATE: Cell = (7, 9);
```

to:

```rust
pub const PLATE: Cell = (7, 8);
```

Close the emulator and run the build and play commands again. From the start, **Right** now opens the door. Three more Right presses take you through it. To change where the door appears, move `DOOR` to an interior tile. Its column is the dividing wall. Keep the switch on an open interior tile on the player's side.

## Source and notices

The game and bundled RGB crates use the MIT license in your generated project’s `LICENSE` file. Cargo fetches the [pinned Rust-GB runtime](https://github.com/zlfn/rust-gb/tree/1f4c0856e13ec4d71f801899e0c64f78cd94e924) separately. The linked runtime, Rust core and compiler builtins retain their notices. Build the cartridge for local play. Rights to redistribute the logo in the pinned startup header remain unresolved. You can find the notices in your game’s `LICENSES/` directory.
