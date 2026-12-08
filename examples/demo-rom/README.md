# Lantern Room

Move one square with a fresh press of the directional pad. Stand beside the lantern and press A to light it. The Rust runtime executes a short GBVM script that changes its appearance over two logical frames.

Prepare the [pinned SM83 toolchain](../../docs/journal/T01/BUILD.md) and run `cargo xtask demo` from the repository root. Open `target/p01/rust/lantern-room.gb` in a Game Boy emulator with DMG support. The ROM reads the controller directly.

Edit [the room source](../../demo/room.json) to change the layout, original artwork or event bytecode. Run `cargo xtask demo` again to play the change. The [paired replay](../../docs/journal/P01/PROGRESS.md) describes the reference version and its expected inputs and pixels.

Run `cargo xtask verify-demo` to test both the playable ROM and a build that exposes internal game state for comparison with C. The playable ROM omits the snapshot and its per-frame writes.
