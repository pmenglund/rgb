# MC14 · Integrate the local Arcade candidate

Shared implementation window from 2026-12-23T20:44:11Z to 2026-12-23T21:34:38Z on the isolated integration branch at baseline `f509193`. The [phase plan](../../initiatives/multicart/phase-2.md) records dependencies and acceptance criteria.

The two workspaces passed format, tests and Clippy. All 48 profile and order combinations built twice with matching digests. The original seven fault controls and all four Raven routes passed. Both inspection profiles diagnosed the missed redraw at frame 19. The six-rune recording passed the independent host and PyBoy verifier and the Mac replay viewer through frame 15,884. The Mac keyboard exercise verified launch, return and reopen. The test ran muted. Emulator audio checks passed. No physical speaker result is claimed.

Early runs caught a stale local fixture revision, a CDPATH-dependent play script, a faulty workspace lint placement and an overly eager release of an old Mac cartridge. A run spanning an edit correctly rejected mixed digests. The final matrix ran on unchanged cartridge sources. The prepared public fixtures required starting Docker Desktop. The checkout remains local. Hosted checks and live model trials are pending.

## Independent review and rechecks

* QA found that reopening from physical RAM could hide a missing save commit. Both save profiles now require a new committed generation with RAM disabled. Both return profiles passed, and Raven can leave Game Over without using a continue.
* Security found that an attached client could infer save progress from digests and that child processes could inherit the live credential. The attached API removes save identifiers and the memory digest while RAM is mapped. Portable recordings still bind the initial copy and need trusted recipients. The approved proxy reads from a private pipe. Grading tools have restricted environments and no credential input.
* Architecture found a failed replacement could drop remote control or the save writer, and a pending save could wait behind a remote step. The Mac app keeps the current writer until startup succeeds and requires reclaiming control before replacing a battery game. Autosave reads committed images without waiting on a step. Close can revoke a step before draining queued reads and writes.

The post-review checks passed for both workspaces, Xcode, native replacement, retry, keyboard return, saved-data replays, MCP inspection, the combined door and Raven controls, and the Mac viewer. An offline client launched the restricted MCP process and passed all three live-grader cases through frame 20, including rejection of a raw memory request, swapped captures and wrong answers. A Swift optional comparison needed a correction before the native checks passed. The private replay digest in the run record identifies the post-review six-rune recording.

[Reproduction commands and measurements](2026-12-23-local.json). Full artifacts stay private under `target`.
