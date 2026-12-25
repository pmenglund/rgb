# RGB v0.1.0 · draft source release

This draft describes the combined branch. Build a fresh release archive from the tested main commit after integration. The earlier [verification run](https://github.com/pmenglund/rgb/actions/runs/51742025745) covers the four-template revision that preceded Beacon Shift.

## What you can build

Start with a blank room, a top-down puzzle, a platformer, Ember Vault or the new ten-deck lighthouse puzzle, Beacon Shift. The lighthouse editor lets you connect rooms, draw animated tiles, place actors and change the conditions for a conversation or a door. The other starters keep their existing formats.

Install the verified source archive using the [source installation guide](../../SOURCE_INSTALL.md). Try the new tools in a fresh directory.

```sh
rgb new --template relay beacon
cd beacon
rgb test
rgb edit
```

Use `rgb debug` to step through movement, inspect memory or stop on a game variable. With `rgb record crossing`, play a short route and save at least one checkpoint. Run `rgb test tests/crossing.json` to compare the game state and every pixel. Use `rgb stats --frames 300` to sample the production build.

## Release scope

The standard source archive uses the existing installer and PyBoy replay. The separate [Rust CLI](../../../tools/native/README.md) in the repository runs gameplay tests in Rust and offers `rgb test --compare` for independent PyBoy comparisons. Both commands use the RGB Pocket engine for recording and debugging. Existing games retain their launchers.

Keep native bundles, generated cartridges and hardware claims out of this source release. Physical verification remains pending. The first installation needs network access for uncached pinned prerequisites.

## Before publication

1. Confirm the main commit passed the required checks. Review the source manifest and notices.
2. Run the release workflow with version `v0.1.0` and publishing disabled. Verify the archive checksum. Repeat the installation, doctor, build and replay checks on clean macOS and Linux prefixes.
3. Obtain explicit owner approval for the selected commit. Publish only the verified standard source archive and its matching checksum.
