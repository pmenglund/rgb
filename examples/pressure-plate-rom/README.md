# Pressure Plate

Walk onto the square switch to open the barred door in the wall. The switch latches, so you can leave it and walk through the doorway. Release and press a D-pad direction for each step.

With the [pinned target toolchain](../../docs/journal/T01/BUILD.md) on your path, run these commands from the repository root:

```sh
cargo xtask pressure-plate
cargo xtask verify-pressure-plate
```

Open `target/p02/pressure-plate.gb` in a DMG-compatible emulator. From the starting square, press Right, Down to step on the switch, then Up and Right three times to cross the doorway.

To change the interaction, edit `PLATE` or the rule in `Room::move_player` and build again. Use an open interior tile on the player's side of the dividing wall for the switch. `DOOR` sets the opening and the wall's column. The artwork for the gate and switch lives beside the rule. [Game rules](src/game.rs) · [Object artwork](src/art.rs)

The replay drives the production ROM with controller input. It checks a blocked attempt, activation, crossing and collisions with the adjacent wall and a pillar against the original walkthrough. The base room artwork comes from the existing Lantern Room assets. [Recorded walkthrough](../../docs/journal/P02/replay.json)

Create your own copy with `cargo xtask new-game ../my-game` from the RGB checkout. [Starter guide](starter-guide.md)
