# RGB Pocket on macOS

Prepare the [Pocket fixtures and pinned host toolchain](../../compatibility/rgb-pocket/README.md).
Run `cargo fetch --locked --manifest-path pocket/Cargo.toml` once. Open
`RGBPocket.xcodeproj` and run the shared RGBPocket scheme on My Mac. The
build phase compiles the Rust library offline for the selected architecture.
Choose **File → Open Cartridge** to play a local game. If a sibling with the
same base name and the suffix `.inspect.json` exists, Pocket reads it too.
A rejected replacement leaves the previous cartridge loaded.

| Control | Keyboard |
| --- | --- |
| D-pad | Arrow keys |
| A and B | X and Z |
| Select and Start | Space and Return |
| Pause or resume | Command-P |
| Controls and inspection help | Command-/ |

Use the pointer to hold a key or press its named accessibility button.
Switching windows releases local input. **Game → Copy Session Path** copies
the directory for [MCP attachment](../../pocket/mcp/README.md). An observer
can read the game while you play. **Grant Codex Control Once** pauses play,
clears buttons and permits one controller. **Reclaim Control** returns the
paused game to you. Resume with Command-P.

Choose **File → Import Replay** with the matching cartridge open. Select the
bundle's `replay.json`. Replay runs on a separate machine with manual input
disabled. **File → Return to Game** restores the paused original session.
The engine checks the cartridge, descriptor, startup and build identity.

If a checkpoint differs, Pocket reports the first frame and saves both
observations in a private JSON file. The dialog shows its path under
`~/Library/Application Support/RGB Pocket/Replays`. Set
`RGB_POCKET_EVIDENCE` to select another directory. The imported recording
stays unchanged. Keep comparisons private because they include game state.

## Verification

Run these from the repository root with an active graphical login.

```sh
xcodebuild -project apps/RGBPocket/RGBPocket.xcodeproj -scheme RGBPocket \
  -destination 'platform=macOS' -derivedDataPath "$PWD/target/rgb-pocket/DerivedData" \
  CODE_SIGNING_ALLOWED=NO test
sh tools/pocket/verify-console.sh
```

The second command builds the same Swift window with an exercise entry
point, checks the C API and drives a private session through the stdio
server. It captures only the test window. For an existing replay bundle,
run `sh tools/pocket/replay.sh headless /path/to/replay.json` and repeat
with `console`. Both modes select the local fixture by digest.
