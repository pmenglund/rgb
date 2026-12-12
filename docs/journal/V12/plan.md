# V12 · Native ROM and CPU stack


Measure fixed ROM load extent, overlay sizes and static WRAM in both the traced native image and V11's timed cartridge. Test whether initializing the native bridge directly in WRAM can remove its mostly empty fixed ROM image. Measure scratch storage for short thread launches separately from the full argument range. Keep cartridge mappings, context capacity, handle aliasing and failure behavior intact.

## Progress


- [x] Inspect the previous commit and locate the pinned inputs.
- [x] Measure the control and implement the change.
- [x] Rebuild, check behavior and record the results.
- [x] Review, resolve findings and commit locally.

## Validation and acceptance


Improve fixed ROM headroom and the observed short-launch CPU stack high-water mark without increasing static WRAM, exceeding a bank, slowing V11 workloads or changing compact game identities. Aim for at least 512 fixed bytes free in the trace build and at least 64 bytes saved on the V11 child workload. Check both limits of the argument range, invalid operands and native coverage. Treat observed writes as workload measurements, not maximum stack bounds. Use the pinned SM83 Rust compiler from [T01](../T01/BUILD.md), the B01 C benchmark, the approved Linux oracle pair and PyBoy 2.9.0. T-cycles count emulated CPU clocks. From the repository root run host formatting, Clippy and `cargo xtask verify`, then put the target compiler first on PATH and run

    cargo xtask verify-extended-benchmark verify-compact-benchmark verify-frame-benchmark verify-viability
    sh tools/verify-native.sh

Use fresh temporary builds for retries. Try at most four variants per hypothesis before inspecting the linked output and deciding whether to continue. Keep only verified results. Keep ROMs and raw traces local. Record commands, timings, rejected changes and review in run.json and PROGRESS.md.

## Decision Log


Use the preceding local stage as the control. Keep earlier evidence and compatibility expectations intact.

Keep the dispatch choice within extended_step. Only private, single-bank helpers move. Initialize the native runtime in place. Measure both drivers independently and retain six launch sizes to detect regressions in long argument lists.

## Surprises and Discoveries


Splitting the argument reader into another function raised the 64-word case from 474 to 496 stack bytes. Moving the selector into a wrapper still used 488. Direct top-level dispatch slowed STOP and other workloads. Selecting the capacity inside extended_step eliminated both regressions. Writing a constructed runtime created a 308-byte stack temporary and failed the startup guard. Passing the runtime as an extra argument changed the measured call boundary. In-place initialization and the original call signature preserved both checks. The first host test build omitted the joypad argument in two test calls. Correcting those calls restored the suite.

## Outcomes and Retrospective


The trace build freed 987 fixed bytes. The one-argument pass fell from 76,056 to 72,720 T-cycles and from 474 to 354 observed stack bytes. The 64-argument case held at 474 bytes. The other V11 costs and V10 compact results held steady. Host, target, native, Pocket and compatibility checks passed. Architecture review identified a future field initialization risk. The initializer now zeros the entire allocation and uses an exhaustive field pattern. A disposable build with an added field failed at that pattern with E0027. Both normal ROMs remained byte-identical and passed the native and timing checks again. QA found no further issues.


Baseline `5d19a63a682344743acf768b60577efe77a55ef8` on the preceding stage. Started 20261212T020008Z UTC.

Finished 2026-12-12T02:11:01+00:00 UTC.
