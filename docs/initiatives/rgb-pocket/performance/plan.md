# RP12 · Reduce CPU time and memory across RGB Pocket games

Started 2026-12-11 16:46:01 UTC from `7e87ffd874e1dae2adaeda3fa84e9be41153a14e` on `task/RP12-engine-performance`. This follow-up to [RP11](../../../journal/RP11/PROGRESS.md) targets the shared Rust emulator and headless Pocket session. Keep game code, console UI, playback speed, audio quality, capture APIs and ten-second default history intact.

## Progress

- [x] 16:50 UTC · Check the baseline, isolated checkout, toolchains, and available DMG and CGB cartridges.
- [x] 16:52 UTC · Profile the control and identify shared CPU and allocation costs.
- [x] 16:57 UTC · Measure candidate changes, keep the wins and add differential tests.
- [x] 17:09 UTC · Verify replay, compatibility, long-run behavior and independent review.

## Experiment and acceptance

Use the same release harness on the archived control and candidate. Exercise Lantern Room, Pressure Plate and GB Pong with fixed inputs, launch the Gosper simulation in GBC Conway and follow the Lost Raven six-rune route. Compare five alternating pairs of fresh processes per game over 3,600 frames at ten seconds of history. Use a title, latest-only, twenty-second and 54,000-frame return-route check on Lost Raven. Separate direct CPU samples of the worker from timings. Inspect live allocations and peak resident memory. Report process CPU including setup and history readback, peak RSS and individual runs.

The initial hypotheses were that per-cycle bus and CPU dispatch dominate emulation, and retaining changed memory pages or RGB runs dominates the history. Sample both systems before selecting changes. Prefer a small change on the measured path. Aim for at least 5% median CPU or 10% peak memory savings on multiple games. Investigate regressions above 3% and reject reproducible material slowdowns. Require equal RGB, cycle, CPU state, memory checkpoints, PCM and retained history results. Keep cancellation, interrupt timing and pinned captures intact. Do not change oracles.

## Steps and evidence

1. Use the pinned SM83 compiler for Lost Raven and the two production DMG fixtures. Use the local pinned compatibility inputs for the other games. Use Rust 1.100.1 for host builds. Store private profiles and binaries under ignored `evidence/RP12-20261211T164601Z/`.
2. Profile the baseline with macOS sample and heap. Check the session with and without retained history. Add focused tests for each selected change. Build and measure each attempt before combining changes.
3. Run `cargo xtask verify`, Pocket verification including CPU vectors and public compatibility, and the Lost Raven oracle. Review only after local verification. Record reproducible commands, limitations and decisions in [PROGRESS.md](../../../journal/RP12/PROGRESS.md) and paired observations in [run.json](../../../journal/RP12/run.json). Leave integration and hosted CI separate.

## Surprises and Discoveries

Pong changed on every step, while Lantern Room and Pressure Plate changed roughly once per ten frames. Sharing screen bands made the largest difference in Pong. Conway needed smaller memory pages to reduce its peak.

## Decision Log

- 16:50 UTC · Scope is RGB Pocket, following RP11. Include two third-party workloads to exercise different programs on the same engine. Use one plan and the project journal for this single investigation.
- 16:52 UTC · Bus::clock led self samples on Lost Raven and Pong (455 and 445). Bounded stepping cost another 178 and 265. Test inlining the bounded step so the frame loop can reuse limit and state checks. Try separating slow clock events if necessary. Keep every cancellation poll and every machine cycle.
- 16:52 UTC · The heaps show 577 allocations in the 10 KiB class and 597 in the 28 KiB class respectively. HistoryFrame::new was also visible in 159 and 179 self samples. Test sharing byte-identical eight-row bands of older pictures and keeping the existing run encoding within each band. Compare per-frame page allocations separately.
- 16:55 UTC · Inlining alone was inconclusive. With the HALT, split-step and disabled-timer changes all five short runs improved. The first band test saved 44% peak RSS on Pong but almost nothing on Conway. Sharing WRAM echoes on 512-byte pages brought Conway down by 34%. Test the next common CPU cost, LCD tile decoding (125 and 132 samples). Try filling blank tiles directly and remove the unused buffer during VBlank.
- 16:55 UTC · Test keeping the full memory arbitration code out of the instruction fetch path (138 Lost Raven read samples). Preserve the pre-clock DMA source.
- 16:56 UTC · Check inlining the smaller clock and keeping idle HALT handling in one place. Compare to the split arbitration trial.
- 17:01 UTC · The owner requested both layers, measured separately. Continue the fixed-ROM GBVM investigation in [V05](../../../journal/V05/plan.md), keeping Pocket comparisons on the original cartridges.
- QA review added coverage for two-dot HALT cycles, pending HBlank DMA, and noisy historical frames pinned across eviction. A separate negative control rejected changes to every compared output field.

## Outcomes and Retrospective

Completed the local Pocket measurements and checks. CPU time fell by 7.5–17.6% and peak resident memory by 16.6–48.1% on the five workloads. The engine-only comparison also improved CPU time across the set. Live heap samples contain more, smaller allocations. The native Mac CPU figures varied widely. See the [report](../../../journal/RP12/PROGRESS.md) for reproduction, scope and the full results.
