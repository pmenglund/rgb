# GE00 · Draft the RGB Studio editing intent

**2026-12-27 01:14:25 UTC.** Start from `5903b1a` on an isolated branch for the requested editor initiative. The draft should show how an author edits a level, sprite or code by hand, how a selection gives Codex precise context, and how the author can check or reject the result. Keep the existing intents intact and leave implementation for a separate decision. Use RGB Pocket's intent format, the relay template, the Rust tooling and GameMaker's public editor documentation. The hypothesis is that the same selection can guide a person and constrain a Codex proposal.

**01:15 UTC.** Claimed `task/GE00-editor-intent`. The existing Studio already edits rooms and pixels. Nine Beacon Shift rooms place a sentry at the same coordinates. A useful demo must distinguish those placements from each other and from their shared sprite and Rust behavior.

**01:17 UTC.** The owner confirmed a graphical editor with no language change. Drafted [RGB Studio](../../initiatives/rgb-studio/INTENT.md) as a separate initiative. The existing Rust validator accepted the original Intake patrol and a one-column move, then rejected a patrol blocked by the wall in column 16. No game files changed.

**01:20 UTC.** UX review added a second project's player image and clarified how a request can expand to one code and art change. Security review clarified which context is shared, how to isolate a preview and what happens on a conflicting save. Both reviewers rechecked the revised intent.

**01:20:59 UTC.** Draft `8f77285` is ready for owner review. Two compiler tests passed. The [run record](run.json) includes commands to reproduce the valid and blocked moves. These checks cover the examples and document only. A specification, implementation and live editor checks remain future work.
