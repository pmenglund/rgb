## Authoring rules in Rust

This is the opt-in `relay-rules` starter. The standard relay walkthrough below also applies. Use Studio for the world and open **src/rules.rs** to change behavior. The interaction adapter translates the world's byte records into actors. The frame loop still handles input, motion, collision and drawing. To slow the sentries, change the shift in `Room::drone` from 4 to 5. Both movement and contact use that hook.

A rule checks its condition against the state before the button press. Choose one transition, one page chain and one sound or silence. `Page(0)` skips dialogue. The gate condition also determines whether a door looks open. Adding `enter(Page(1))` by mistake makes the Rust compiler point at the invalid destination. A missing door target in Studio reports the room, object and field.

### Give one route an extra condition

In Studio, select the lift at (17, 9) in Dock and choose **Open Door Requirement**. The inspector shows Dock (ID 0) → Intake (ID 1). Edit `requirement` in `src/rules.rs` to change both the door tile and what happens when the player presses A. Keep the supplied `gate` in `interaction` for the success and denial responses.

The example in `host/dock.patch` requires lamp 1 on and lamp 4 off in addition to the placement settings. It matches the two permanent room IDs. The first field of `Role::Door` is the runtime destination used by `enter`. The second is the destination's stable ID. Doors with the same source and destination share this condition. Use **Edit This Object** for the individual lamp settings.

The original Dock already satisfies these constraints whenever it opens. To expose the difference, the host test clears the masks in memory and repeats the test with each room ID changed. The saved world stays intact.

```sh
rgb build
patch -p1 < host/dock.patch
cargo test --locked --offline --manifest-path host/Cargo.toml --features dock
patch -R -p1 < host/dock.patch
```

After editing a door, choose **Test Rules** in Studio or run `rgb test --rules`. The check compiles the saved world in a private copy, reads the last tile drawn and presses A for every door across all 256 lamp combinations. It repeats with both masks cleared in memory. On a mismatch, use **Show Door** or **Open Requirement** in Studio. The CLI exits with a failure status and supports `--json` for automation.

A condition can be consistently wrong in both places. Copy the [example suite](#check-the-intended-behavior) below into `tests/rules/expectations.json`. With the Dock patch applied, add `"require_on": [1], "require_off": [4]` to the door’s `expect` object. The same check now verifies the intended gate and locked tone. Run `rgb test --compare` for the cartridge replay.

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

For the chime lesson, set the period of the first keeper case (power 3) to 1900 and leave the repeat (power 35) at 1790. Run **Test Rules**. Use **Show Keeper** and **Open Interaction** to inspect a mismatch. Use `patch -R -p1 < lens.patch` to reverse just the example on an otherwise unchanged game. Restore the corresponding expectation when reversing either patch. Rebuild with `rgb build` to update the production cartridge. Keep reviewed screenshots unchanged.
