# GE00 · Draft the RGB Studio editing intent

**2026-12-27 01:14:25 UTC.** Start from `5903b1a` on an isolated branch for the requested editor initiative. The draft should show how an author edits a level, sprite or code by hand, how a selection gives Codex precise context, and how the author can check or reject the result. Keep the existing intents intact and leave implementation for a separate decision. Use RGB Pocket's intent format, the relay template, the Rust tooling and GameMaker's public editor documentation. The hypothesis is that the same selection can guide a person and constrain a Codex proposal.

**01:15 UTC.** Claimed `task/GE00-editor-intent`. The existing Studio already edits rooms and pixels. Nine Beacon Shift rooms place a sentry at the same coordinates. A useful demo must distinguish those placements from each other and from their shared sprite and Rust behavior.

**01:17 UTC.** The owner confirmed a graphical editor with no language change. Drafted [RGB Studio](../../initiatives/rgb-studio/INTENT.md) as a separate initiative. The existing Rust validator accepted the original Intake patrol and a one-column move, then rejected a patrol blocked by the wall in column 16. No game files changed.

**01:20 UTC.** UX review added a second project's player image and clarified how a request can expand to one code and art change. Security review clarified which context is shared, how to isolate a preview and what happens on a conflicting save. Both reviewers rechecked the revised intent.

**01:20:59 UTC.** Draft `8f77285` is ready for owner review. Two compiler tests passed. The [run record](run.json) includes commands to reproduce the valid and blocked moves. These checks cover the examples and document only. A specification, implementation and live editor checks remain future work.

**2026-12-27 01:24:24 UTC.** Reopened the draft at `065bb44` to incorporate the recommended editing tools. The first demonstration should let an author pause Pocket, select an object and ask Codex about that exact moment. Check the interaction against Pocket's capture, replay and permission rules and verify that the draft covers manual editing, scoped changes and hardware feedback. The working hypothesis is that linking published object state to the source of its matching build can connect a paused selection to the same inspector used during editing.

**01:26 UTC.** Pocket's existing headless test replayed the normal and missed-redraw cartridges. Both first reported an open door on frame 16. Each frame's pixels matched its archived screenshot. The door occupies a background tile, so a picker limited to hardware sprites would miss the example.

**01:28:30 UTC.** Revised the [intent](../../initiatives/rgb-studio/INTENT.md) in `cf8f7e9`. It leads with the paired pictures, connects the selection to a read-only question in Pocket and describes how to try a requested repair in Studio. UX and security reviews found no material gaps. The [verification record](20261227T012424Z.json) covers the existing capture and replay behavior. Object selection in Pocket and the new editor features remain proposals for owner review.

**2026-12-27 01:29:14 UTC.** Reopened the draft at `670f0fa` to make native macOS development in Swift an explicit requirement. Check launch, editing and the Pocket handoff against the existing Mac app and Rust tools. The proposed split keeps Mac interactions in Swift and project behavior consistent with the CLI.

**01:30:23 UTC.** [Draft `656f807`](../../initiatives/rgb-studio/INTENT.md) now specifies Swift on macOS. It proposes SwiftUI and AppKit, checks editing from Finder and preserves the paused selection when moving from Pocket to Studio. The [document checks](20261227T012914Z.json) passed. The app remains proposed.

**2026-12-27 01:31:32 UTC.** Martin Englund accepted the [RGB Studio intent](../../initiatives/rgb-studio/INTENT.md) and requested a draft specification. The reviewed file matched the recorded SHA-256 from `656f807`. Only status, reviewer and acceptance date changed. GE01 will record specification work separately. No implementation was authorized.
