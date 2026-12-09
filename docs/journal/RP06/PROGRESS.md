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
