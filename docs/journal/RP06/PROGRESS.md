# RP06 · Play and inspect the same Mac console

Started 2026-12-09 04:56:19 UTC on `task/RP06-mac-console` at
`8ae227d2a3471904c863f229f0231851be07a489`. Use the RP03 session, RP04
builds and RP05 local service. The hypothesis is that immutable RGB copies
through a small Rust ABI will keep the display, input and MCP on the same
run while allowing independent teardown. Require C lifetime and bounds
checks, Xcode tests, keyboard and pointer play, focus changes, two window
sizes, rejected replacements, replay and read-only reconnects. Stop on
unsafe ownership or discrepancies between the display and the machine.

**05:06 UTC.** A C caller checked 12 game lifetimes, null and short
buffers, stale tokens, cross-type misuse and independent image lifetime.

**05:10 UTC.** The installed Xcode simulator plug-in could not load a
required DVTDownloads symbol. First-launch setup requested macOS
authorization. Compiling the app directly with the Xcode Swift compiler
worked, so native testing continued.

**05:15 UTC.** The first screenshots showed unwanted interpolation.
Core Graphics with interpolation disabled produced solid 4× and 5× blocks.
The first accessibility probe could not enumerate the SwiftUI gestures.
Native AppKit buttons now expose all eight labels and actions. The exercise
also passed all 66 Lantern comparisons, keyboard, focus and outside release
checks. Direct XCTest passed all three tests. Both Mac modes replayed the
same local Pressure Plate evidence through frame 16.

**05:21 UTC.** Review prompted a serial display and input queue, rejection
of late frames after replacement, joined replay shutdown and cleanup of
failed socket setup. Added focused Space activation, an accessible status
and pending alerts. Rechecked the native window, twelve cancelled replays,
MCP reconnects and both Rust workspaces. The [run record](20261209T045619Z.json)
identifies the two local screenshots. The Xcode scheme run remains pending
system setup. Direct Swift compilation, the arm64 build phase, XCTest and
the real AppKit window passed independently. No remote CI or live R5 claim.

## Export selected replay checkpoints from the console

Started 2026-12-09 19:25:02 UTC on `task/RP06-replay-export` from
`b6699957f0fdf10233afa45c1c9f2eb955aafe72`. RP03 already records
inputs, RP05 exposes digest-only observations and RP06 imports
recordings. Test whether the owner can export chosen retained frames
from a paused console to a fresh private directory, then replay the
same bundle headlessly and in the app. Reject overwritten destinations,
missing frames, running or delegated sessions and playback. Stop if
export changes the game or includes ROM bytes, mapped memory or
credentials. Preserve the existing private diagnostic export.

**19:29 UTC.** The first native round trip selected frames 15, 16 and
53 after the controller released the game. All three pictures and
observations matched MCP. The paused frame and cycle held steady.
Both players verified the new folder through frame 53. Its seven
files had owner-only permissions. The C caller also exercised null,
empty, duplicate, reversed and out-of-range selections, a busy game,
an existing directory and a closed handle. The diagnostic exports
still passed five replay and 30 observation schema checks.

**19:38 UTC.** The first Linux run had compiled its test before the new
selection check landed. The updated validator stopped on the missing
recording. A fixed source copy passed. QA and security review identified
partial writes and the limits of Unix privacy on shared storage. Export
now checks ownership and mode before writing, uses a temporary sibling
and publishes with a no-replace rename. An injected failure left no
recording or temporary folder. The chooser warns about shared storage.

After review, the Linux and Mac suites passed six replay and 32 observation
schema checks, 156 publications, all 14 MCP tools and 14 compatibility
cases. Both Mac modes replayed both Linux recordings. The Mac export
matched the independently stepped Linux input log and all three PNGs.
Offline Linux also replayed that export through frame 53. All four Xcode
tests passed with the existing thread priority warning during cartridge
opening. The native exercise drove export programmatically. It did not
click through the system folder picker. The [run record](20261209T192502Z.json)
links local evidence. No private files were uploaded.

## Choose history duration in the Mac player

Started 2026-12-09 19:38:28 UTC on `task/RP06-history-setting` from
`86a6ec141a74cad97ffbb80a6d19b17489f50df5`. The headless runner lets
developers select 0–20 seconds. The Mac bridge opens every session with
ten seconds. Test whether an owner preference applied at the next open
can use the same RP03 ring without disturbing the active session, export
or MCP observers. Require a ten-second default, latest-only at zero,
rejection above the worker limit and stable input and replay results.

Finished 2026-12-09 19:45:53 UTC after 445 seconds. Frame History saves
the next cartridge’s window. Selecting latest-only left the open game
intact. An attached MCP client could inspect frame 3 and received
`frame_evicted` for frame 2 in a latest-only session. The bridge rejected
21 seconds. QA asked for proof of the legacy default after rollover.
Both Mac and offline Linux retained the same 598 of 650 frames through
the original entry point and an explicit ten-second window.

Both hosts passed the scripted suite, all 14 MCP tools and 14 compatibility
cases. Both Mac replay modes reached frame 53. Five Xcode tests passed
with the existing priority warning during cartridge opening. The tests
changed the preference programmatically. The [run record](20261209T193828Z.json)
identifies the local evidence. No recordings were uploaded.

## Show the failing instruction address and last picture

Started 2026-12-09 19:51:13 UTC on `task/RP06-fault-location` from
`145236189654b8ae2ff1f20b0861a73046f1c644`. RP01 and RP03 already
record a stopped CPU’s program counter and completed frame count. The
console currently discards both on a fault. Test whether carrying them
through the same bridge status read lets the player report the address,
retain the last image and avoid showing a normal pause. Use synthetic
cartridges that fault at entry or after one picture. Require the correct
address, no invented picture, inspectable retained pixels and successful
replacement. Keep internal bridge errors and replay failures distinct.

Finished 2026-12-09 19:55:58 UTC after 285 seconds. The Mac console
reported PC `0x0100` before the first picture and `0x0106` after
frame 1. It displayed the retained image even when the CPU stopped
before the next display refresh. Reopening restored play. QA found
that clearing the displayed mask hid the Right input still applied at
the stop. The console now preserves it and clears local input tracking.
The tests compare the displayed mask with the worker’s status.

After review both Mac and offline Linux passed the bridge tests and
headless replay. Six Xcode tests passed. The native check covered all
66 Lantern pictures, 14 color pictures, control, reconnect and replay
through frame 53. Xcode still warned about thread priority when waiting
for the worker. See the [run record](20261209T195113Z.json) for commands
and local hashes. No recordings or ROMs were uploaded.

## Launch both production cartridges using the shared Xcode scheme

**19:57:13–19:57:29 UTC, 16 seconds.** The earlier Xcode setup issue is
resolved. Built the Debug app at `ea8f2a2` and launched its executable
with `--rom` for each production cartridge. The observer verified each ROM
hash and mapped header bytes. Both games rejected pause and kept playing
after disconnect. Lantern Room advanced from the capture at frame 26 to
frame 44 on reconnect. Pressure Plate advanced from 22 to 39. Both
screens showed the starting rooms. Closing each app removed its session.
The [launch record](20261209T195713Z.json) identifies the builds and
private captures. The system picker and physical dragging were not tested.

## 2026-12-09 22:42:59 UTC · Keep the window controls clear of the bezel

At `f37d71d` the shell scales its top margin with the window, while the
native controls keep their size. Reserve space above the display for the
three AppKit buttons. Check clearance at the minimum, default and enlarged
sizes, integer LCD pixels and the existing keyboard and mouse behavior.
Keep the native controls and the original window dimensions.

Finished at 22:47:03 UTC after 244 seconds. The three buttons ended
23 points from the top at each tested size. Moving the face down to a
minimum bezel inset of 32 points left 9 points clear. The top corners and
rim stop growing near the controls. [Six Xcode tests and the console exercise](20261209T224259Z.json)
passed, including 66 Lantern pictures, 14 color pictures and all eight keys.
Focused AppKit previews and logs stay local. Xcode still reports the
existing thread-priority warning.

## 2026-12-10 05:55:54 UTC · Isolated Mac fixture checks

At `fe322fe`, two Xcode tests failed with error 3 when the fixture
directory was outside the checkout. Both looked only in the default
directory. They now share a lookup and explain how to pass the fixture
path through Xcode. All six tests passed with each location. An explicitly
missing directory failed both cartridge tests even with a default ROM
present. Swift lint and the console exercise passed, including all eight
accessible controls, 66 Lantern pictures, 14 color pictures and replay
through frame 53. The Mac was locked during the hands-on check. Physical
window dragging and the system picker remain unverified.

[Run record](20261210T055554Z.json) · Finished at 06:10:48 UTC after 894 seconds.

## 2026-12-10 07:23:15 UTC · Open cartridges and move the Mac window

At `561a6cd`, the system picker opened both production cartridges in
the same Debug window. Moving right and pressing X lit the lantern.
In Pressure Plate, Right followed by Down removed the bars from the door.
Dragging the top strip moved the window in both games. The pointer stayed
over the grip, play continued and all eight accessible buttons stayed
released. File → Close exited the app.

The sharing indicator covered the native buttons during the drag check.
The [previous clearance measurements](20261209T224259Z.json) cover the
three native controls. Both ROMs matched the fixture manifest.
[Run record](20261210T072315Z.json) · Finished at 07:25:19 UTC after 124 seconds.

## 2026-12-10 21:28:22 UTC · Time the Mac console build

Measure clean and unchanged Xcode builds at `5ded5ee` with the pinned
Rust compiler, offline dependencies and a fresh DerivedData directory.
Check whether the app links again when the Rust library is identical.
Keep Cargo's dependency checks and the optimized emulator. Require an
unchanged rebuild to leave the library intact, a Rust edit to reach
the app, and the Mac tests to pass. Stop if a build can use stale code.

The previous script copied the 11 MB Rust library every time. Xcode
then linked the Debug app twice even when the bytes matched. The script
now copies only a missing or changed library. Cargo still checks the
sources, toolchain and lockfile on every build.

Five paired rebuilds in the same directory took a median of 1.49 seconds
before and 1.12 seconds after. One pair was slower. Every updated build
skipped both link steps. All ten produced identical Rust and linked
Debug libraries. Changing a Rust message changed the app, restoring it
reproduced both hashes and moving the library aside triggered a new copy.
An unchanged Release build also skipped the linker.

All six Mac tests passed with the existing thread priority warning during
cartridge opening. The parallel compilation trials either linked too early
or ran sequentially. Kept the original Xcode project and make no claim
about clean-build speed. [Run record](20261210T212822Z.json).

Finished at 21:35:48 UTC after 446 seconds.
