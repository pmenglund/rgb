# V11 · Extended GBVM performance against C


Measure whole scheduler workloads on the same emulator with interrupts masked. Build a separate, untraced cartridge using examples/native-rom's dependencies, NativeRuntime::run_cartridge_pass and the real MBC5 mapper. Compare with the unchanged B01 C update call. Cover postfix arithmetic, conditional flow, calls and returns, indirect variables and a physical read from a switched bank. Add controls for the scheduler and stack pressure for V12. Use reviewed bytecode patterns in compatibility/programs/core.json and tools/test-core-parity.py for address relocation.

## Progress


- [x] Inspect the previous commit and locate the pinned inputs.
- [x] Measure the control and implement the change.
- [x] Rebuild, check behavior and record the results.
- [x] Review, resolve findings and commit locally.

## Validation and acceptance


Require known B01 images and pinned PyBoy, the same results and global 7 on each side, independent expected outputs and matching behavior with and without complementary stack markers. Check the call boundaries, masks and clock, reject a corrupt program and reproduce the reports on fresh builds. Rank Rust minus C per workload. Do not describe the mixed costs as per-opcode timings or time the tracing cartridge. Use the pinned SM83 Rust compiler from [T01](../T01/BUILD.md), the B01 C benchmark, the approved Linux oracle pair and PyBoy 2.9.0. T-cycles count emulated CPU clocks. From the repository root run host formatting, Clippy and `cargo xtask verify`, then put the target compiler first on PATH and run

    cargo xtask verify-extended-benchmark
    sh tools/verify-native.sh

Use fresh temporary builds for retries. Try at most four variants per hypothesis before inspecting the linked output and deciding whether to continue. Keep only verified results. Keep ROMs and raw traces local. Record commands, timings, rejected changes and review in run.json and PROGRESS.md.

## Decision Log


Use the preceding local stage as the control. Keep earlier evidence and compatibility expectations intact.

Use the native dependency lock with a separate timing entry point. Reuse the B01 call and core fixture relocator and keep the compact measurements separate.

## Surprises and Discoveries


The first control reproduced B01. A fresh comparison rejected a Python tuple versus the JSON list of counts. Canonicalizing the in-memory count sequence and checking each shared one-repeat cost against its full pass resolved this. Deliberately corrupting the Rust immediate failed readback.

## Outcomes and Retrospective


Reproduced 15 complete workloads and 11 linear marginal comparisons. Native, host, generated and C benchmark checks passed.


Baseline `06586b8632dbe9f4f40e223c97031d70235a1464` on the preceding stage. Started 20261212T015031Z UTC.

Finished 2026-12-12T02:00:00+00:00 UTC.
