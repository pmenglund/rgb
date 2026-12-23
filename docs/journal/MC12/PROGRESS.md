# MC12 · Pocket battery saves

At 20:44:50 UTC on 2026-12-23, the isolated worktree was clean at `f50919357d2d4be1329b9236424cf8a309eabf61`. Acceptance covers the narrow battery mapper profile, committed transactions across reset and reopen, safe private save ownership, and replay validation before any input executes. Rust 1.100.1, Cargo 1.100.1 and Apple Swift 6.4.4 were present on arm64 macOS.

The mapper uses hardware facts from Pan Docs revision `38c5a295bb8dbadfa3f2aa07cc56e53ae811a67a`, SPDX CC0-1.0. The original implementation follows the mapped address and register facts in [MBC5.md](https://github.com/gbdev/pandocs/blob/38c5a295bb8dbadfa3f2aa07cc56e53ae811a67a/src/MBC5.md#L8-L46), and the CGB flag, mapper, size and checksums in [The_Cartridge_Header.md](https://github.com/gbdev/pandocs/blob/38c5a295bb8dbadfa3f2aa07cc56e53ae811a67a/src/The_Cartridge_Header.md) at lines 47–59, 140–213 and 430–451. No upstream implementation was copied.

Disabling cartridge RAM completes a save transaction. The machine retains its last committed immutable image even if another transaction starts. Pocket polls the generation from a Mac save queue and atomically installs a ROM-bound file under the full digest. Native fault tests exposed a deferred writer release and a stale autosave callback. Explicit close now releases the writer and invalidates older callbacks before closing or replacing the game.

The synthetic mapper, session, replay CLI and Mac exercise passed. These checks cover reset, borrowed memory and DMA access, observer denial, save A versus B, writer contention, repair and retry, same-image replacement and subprocess termination before the final rename. All default emulator and Pocket workspace tests, Clippy and the JSON contract gate passed.

The existing production fixtures failed the build revision gate. A fresh pinned build is in progress. Public compatibility archives and Single Step Test vectors were unavailable locally. Hosted CI, independent review and device validation remain pending. [Run record](2026-12-23-local.json)

**Integration follow-up.** The integrated candidate passed the full Pocket suite with rebuilt production fixtures, 498,000 CPU comparisons and the prepared public compatibility cases. Xcode tests and native console tests passed. The original milestone JSON records what was available before integration. See [MC14](../MC14/PROGRESS.md).
