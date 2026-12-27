## Authoring rules in Rust

This is the opt-in `relay-rules` starter. The standard relay walkthrough below also applies. Use Studio for the world and open **src/rules.rs** to change behavior. The interaction adapter translates the world's byte records into actors. The frame loop still handles input, motion, collision and drawing. To slow the sentries, change the shift in `Room::drone` from 4 to 5. Both movement and contact use that hook.

A rule checks its condition against the state before the button press. Choose one transition, one page chain and one sound or silence. `Page(0)` skips dialogue. The gate condition also determines whether a door looks open. Adding `enter(Page(1))` by mistake makes the Rust compiler point at the invalid destination. A missing door target in Studio reports the room, object and field.

### Try a chime for the Lens keeper

Start with an unedited game. Build once to compile the world. The host tests run the real game with a recording controller and sound port.

```sh
rgb build
cargo test --locked --offline --manifest-path host/Cargo.toml
patch -p1 < lens.patch
cargo test --locked --offline --manifest-path host/Cargo.toml --features chime
rgb test --compare
rgb play
```

The example patch changes only `src/rules.rs`. It selects a higher tone when an NPC in room ID 8 turns on lamp six. A second conversation keeps the ordinary confirmation. Reset the deck and collect the lens again to hear the chime again. The test feature selects the expected sound in the host harness. The game itself has no feature switch. Run `rgb setup --pyboy` before using `--compare` or use `rgb test` for the built-in runner.

Use `patch -R -p1 < lens.patch` to reverse just the example on an otherwise unchanged game. Rebuild with `rgb build` to update the production cartridge. Keep reviewed screenshots unchanged.
