# V13 · Bring extended GBVM costs within five times C

From a clean local checkout of bfe3d81 on main, use the unmodified scripts in tools/benchmark-extended.py and the B01 control to identify and cut shared per-instruction work. The user wants every cycle ratio in the GBVM guide at or below five, with lower costs where feasible. V11 measured the gap and V12 recovered fixed-ROM space. Both tasks are complete. Apply the new limit to whole passes and marginal costs.

## Milestones

First build both examples/native-rom drivers in disposable copies with tools/prepare-target-workspace.sh and tools/build-extended-benchmark.sh. Run cargo xtask verify-extended-benchmark to reproduce the selected V12 numbers. Inspect the linked code for time spent returning full steps, decoding operands, switching banks and resuming contexts. Test a change to one shared cost at a time and measure the resulting cartridge.

Then fix the remaining operations in crates/rgb-vm and its SM83 cartridge adapter. Require the same callbacks, error order, PC, stack, global writes and bank restoration. Add tests for boundaries and fail a synthetic measurement exceeding the new budget. Keep the benchmark programs, call boundary and pinned C image unchanged. Check both traced and untraced images and the existing compact path before changing any selected reports.

Finally store new reports in docs/journal/V13, point reference/extended-revision to the reproduced results and update docs/GBVM-BENCHMARKS.md, README and the benchmark notes. Compare the raw counts and document remaining overhead. Recheck clean builds, resolve independent review findings and leave the result on its local task branch.

## Plan Layout

This plan and record.md in docs/journal/V13 cover the full experiment. Record each variant, observation and decision in the record. Keep the selected JSON measurements, progress and run record with the task. Raw images, disassembly and intermediate logs stay in ignored evidence storage.

## Progress

- [x] Inspect the previous commit and locate the pinned inputs.
- [x] Measure the control and implement the change.
- [x] Rebuild, check behavior and record the results.
- [x] Review, resolve findings and commit locally.

## Validation and acceptance

Compare integers for all 15 full workloads and 11 increments. Rust must cost at most five times C on every row, without slowing previously passing rows. Preserve the compact reports, stack and WRAM gates, at least 512 fixed bytes free on the traced cartridge and no bank over 16 KiB. The quick check is python3 -B tools/test-extended-benchmark.py. The decisive check is a new emulator run of the unchanged suite. Use the pinned SM83 Rust compiler from [T01](../T01/BUILD.md), the B01 C benchmark, the approved Linux oracle pair and PyBoy 2.9.0. T-cycles count emulated CPU clocks. From the repository root run host formatting, Clippy and `cargo xtask verify`, then put the target compiler first on PATH and run

    cargo xtask verify-extended-benchmark verify-compact-benchmark verify-frame-benchmark
    cargo xtask verify-target-vm verify-demo verify-viability
    sh tools/verify-native.sh

Use fresh temporary builds for retries. Try at most four variants per hypothesis before inspecting the linked output and deciding whether to continue. Keep only verified results. Keep ROMs and raw traces local. Record commands, timings, rejected changes and review in run.json and PROGRESS.md.

## Decision Log

V11 and V12 are historical controls. Keep their reports immutable. Optimize shared runtime code in the same isolated checkout using a new branch. Public behavior, oracle fixtures, bytecode, clock, controls and benchmark driver stay unchanged.

Preserve the V10 compact selection and all earlier measurements. Select the V13 extended reports and enforce an inclusive integer ceiling of five times C for every measured pass and increment. Keep operand batching opt-in for cartridges with immutable fixed ROM. Use the existing mapper helpers in fixed ROM to restore the selected bank on every return.

## Surprises and Discoveries

The V12 control reproduced exactly. Using the cartridge word reader alone left a switched word at 16,984 T-cycles. The scheduler, dispatch, fixed operands and address resolution together reduced it to 6,296. Borrowed ROM references and a separate stack-variable helper were discarded. See record.md for the individual experiments.

## Outcomes and Retrospective

All 15 pass and 11 marginal costs improved over V12 and measured below four times C. The largest ratios were 3.84 and 3.77 respectively. Two complete builds reproduced the reports. Host verification, native parity, the compact controls, both game replays, Pocket and all 134 defined opcodes passed locally.

Baseline `bfe3d81a5980157bf0e4b65543d75d58243d0146` on the preceding stage. Measurement window started 2026-12-12 05:56:15 UTC.

Finished 2026-12-12 06:16:15 UTC.
