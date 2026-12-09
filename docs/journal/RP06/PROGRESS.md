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
