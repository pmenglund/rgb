# MC09 · Diagnose a missed Pressure Plate redraw

2026-12-23. Started at 20:45:03 UTC from `f509193` in the isolated MC10 worktree. This check depends on the inspected arcade ROM, the disposable redraw fault, and the real headless Pocket server.

The verifier selected Pressure Plate through the player menu in three randomly ordered trials. The latch opened at frame 19 in each trial. The faulty doorway still showed bars in the first open picture. The other pictures agreed outside the doorway. Clean and restored images each passed all 20 Pressure Plate checks. The faulty image missed three checks, and crossing the doorway repainted its tile. The test checks the uncovered first-open picture before crossing.

Each recording replayed independently. Negative cases rejected the wrong frame, altered answers, swapped or missing capture references and missing tool calls. The offline verdict passed against supplied fixtures. Live diagnosis stays pending.

Reproduce with `cargo xtask verify-multicart-play --door`. The shell writes private runs under the chosen multicart output directory. The [run record](2026-12-23.json) contains the observed frame and checkpoint counts. The ROM, pictures, transcripts, and local project configuration stay private.
