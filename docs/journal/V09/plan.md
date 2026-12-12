# V09 · Shared frame processing


Measure the time spent handling input and display updates in Lantern Room and Pressure Plate. Both games call Dmg::end_frame in crates/rgb-target/src/lib.rs. Video address checks may duplicate guarantees of VideoAddress. Use linked function boundaries, LCD polling and the normal movement and collision routes to separate work in the adapter from game work. Keep the order and number of physical I/O operations.

## Progress


- [x] Inspect the previous commit and locate the pinned inputs.
- [x] Measure the control and implement the change.
- [x] Rebuild, check behavior and record the results.
- [x] Review, resolve findings and commit locally.

## Validation and acceptance


Beat both V08 replay totals in active T-cycles with unchanged game state, pixels, input latency, valid VBlank stores and WRAM. Compare the original 66 Lantern frames and 20 Pressure Plate checkpoints. Check both ROMs with independent stack markers and keep the compact ceilings. If a faster display loop changes batch lengths, require identical store addresses, order and values with a valid scanline for every store and independently pin the new physical schedule. Use the pinned SM83 Rust compiler from [T01](../T01/BUILD.md), the B01 C benchmark, the approved Linux oracle pair and PyBoy 2.9.0. T-cycles count emulated CPU clocks. From the repository root run host formatting, Clippy and `cargo xtask verify`, then put the target compiler first on PATH and run

    cargo xtask verify-frame-benchmark verify-demo verify-pressure-plate verify-starter verify-target-vm verify-viability verify-compact-benchmark

Use fresh temporary builds for retries. Try at most four variants per hypothesis before inspecting the linked output and deciding whether to continue. Keep only verified results. Keep ROMs and raw traces local. Record commands, timings, rejected changes and review in run.json and PROGRESS.md.

## Decision Log


Started 2026-12-12 01:25:47 UTC from d4e29b2861b7e88c331845d260c15e58451bdaac. V08 includes V07. Use one isolated checkout and branch from each completed stage. V10 will optimize the scheduler, V11 will measure the extended interpreter against C and V12 will measure and reduce native memory. The sequence shares a single baseline at each step. Leave main and origin untouched.

Retain the checked slice and the monochrome cutoff. QA requested explicit production LCD checks, an exact initial picture and update check, and complete records. Added all three plus a negative control.

## Surprises and Discoveries


The 32-write batch fell from seven VBlank windows to four. Testing found an early publication in the PyBoy inspector, now guarded by a startup replay.

## Outcomes and Retrospective


The shared replays and compatibility checks passed. The Pocket suite and Mac tests passed on rebuilt fixtures. See [results](PROGRESS.md).

Finished 2026-12-12T01:42:48+00:00 UTC.
