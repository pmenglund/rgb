# RGB Pocket on macOS

Prepare the [Pocket fixtures and pinned host toolchain](../../compatibility/rgb-pocket/README.md).
Run `cargo fetch --locked --manifest-path pocket/Cargo.toml` once. Open
`RGBPocket.xcodeproj` and run the shared RGBPocket scheme on My Mac. The
build phase compiles the Rust library offline for the selected architecture.
Choose **File → Open Cartridge** to play a local game. If a sibling with the
same base name and the suffix `.inspect.json` exists, Pocket reads it too.
A rejected replacement leaves the previous cartridge loaded.

Pocket plays cartridge sound during live play and paced replays. Choose
**Game → Mute Sound** to silence this window while the chip keeps running.
Pause, close and cartridge replacement discard queued audio. A disconnected
output device leaves gameplay running. Pocket retries when audio is available.

The supported cartridge sizes are 32 KiB for ROM-only games and 128 or
512 KiB for RAM-less MBC5 games. A mismatched header is rejected.

If the CPU reaches an unsupported instruction, the console shows **Stopped**
and reports the program counter and last completed frame. The last picture
remains available for inspection. A fault before the first picture leaves
the screen blank. Reopen the cartridge to restart.

| Control | Keyboard |
| --- | --- |
| D-pad | Arrow keys |
| A and B | X and Z |
| Select and Start | Space and Return |
| Pause or resume | Command-P |
| Inspect the paused frame | Command-J |
| Previous or next object in the inspector | Command-[ or Command-] |
| Controls and inspection help | Command-/ |

Use the pointer to hold a key or press its named accessibility button.
Switching windows releases local input. **Game → Copy Session Path** copies
the directory for [MCP attachment](../../pocket/mcp/README.md). An observer
can read the game while you play. **Grant Codex Control Once** pauses play,
clears buttons and permits one controller. **Reclaim Control** returns the
paused game to you. Resume with Command-P.

Choose **RGB Pocket → Frame History** (Command-,) to set how much play
the next cartridge keeps. The default is 10 seconds of emulated time.
Choose 1–20 seconds or **Latest frame only**. This also sets the history
available to attached MCP clients. Changing the preference leaves the
current session and saved recordings intact.

### Arcade saves and private replays

For RGB Arcade, hold Space and Return together for about half a second and release both to get back to the menu. Use X to resume, or Z to request a new game. Confirm with X or cancel with Z. See the [Arcade guide](../../examples/multicart-rom/README.md) for the three checkpoint rules.

When you open a battery-backed Arcade image, Pocket keeps its own 8 KiB RAM image with a ROM identity and checksum under `~/Library/Application Support/RGB Pocket Saves/<ROM SHA-256>/battery.sav`. Only one window may write to that save. Close the other copy before reopening the cartridge. If Codex controls a battery-backed game, choose **Reclaim Control** before replacing it. A failed replacement keeps the current game and its save writer. The player flushes completed transactions in the background and on close or replacement. If a flush fails, preserve the original file, check available space and permissions, and choose **Game → Retry Battery Save**. A changed, damaged or newer save remains protected.

To replay a session that begins with existing progress, keep a private owner-only copy of the initial `battery.sav` **before opening the game**. Keep it separate from your live save and recording. When opening the recording, select that copy if prompted. The headless replay binary accepts `--initial-save /absolute/path/to/copy.sav` after the ROM and optional descriptor. Replay checks the digest before starting and uses disposable RAM. Attached MCP clients receive neither battery bytes nor the initial save digest. A portable recording retains a digest to verify the initial copy. Someone who knows the possible save states could infer progress from that digest. Keep the files private and share recordings only with trusted recipients.

To save a recording, reclaim control if needed and pause with Command-P.
Choose **File → Export Replay** (Command-E). Select a parent folder and
enter the frames to keep in increasing order, separated by commas.
The dialog shows the retained range and starts with the latest frame.
For the Pressure Plate crossing, select `15, 16, 53` to compare the two
latch pictures and the player beyond the door.

Pocket creates a new folder with the input log from startup
through the last selected frame, plus a PNG and JSON observation for
each checkpoint. Observations include registers, a memory digest and
any published game objects. The ROM, raw memory and session invitations
stay out of the export. Pocket checks owner-only Unix permissions before
writing. Choose a trusted local folder. Inherited access rules, shared
volumes and sync services may still expose the contents. The original
game stays paused.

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
Both checks default to `target/rgb-pocket/fixtures`. If you set
`RGB_POCKET_FIXTURES` to a custom fixture directory, run
`export TEST_RUNNER_RGB_POCKET_FIXTURES="$RGB_POCKET_FIXTURES"` before
`xcodebuild` so Xcode passes that directory to the test process.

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

## Check cartridge audio on a Mac

The native test harness can also render the first 240 video frames of
audio from a game that starts with music. These commands use the same Rust
session, C bridge, stereo conversion and Mac mixer as the window. Choose a
new WAV path for each capture. The offline check requires access to the Mac
audio component registry and does not play through a physical speaker.

```sh
sh tools/pocket/build-console-check.sh target/rgb-pocket/audio
target/rgb-pocket/audio/Exercise audio target/lost-raven/lost-raven.gbc target/rgb-pocket/audio/title.wav
```

The core generates interleaved 48 kHz stereo PCM. It keeps the latest 4,096
stereo frames if the reader falls behind. The Mac queues roughly two video
frames before starting and drops the backlog if over 100 ms accumulates.
Headless sessions need no sound device. Replay bundles keep their existing
format and regenerate audio during playback from the same engine revision.
