# V08 · Compact GBVM pass boundaries and assignments


Long scripts return to their caller after 17 instructions. Reduce the cost of that return and resumption and the cost of copying or assigning words so scripts have more time in the same frame. Started 2026-12-11 20:52:09 UTC at `6f363f328bfbcfc9996adb119246f40958ff49c7` in the separate `task/V08-gbvm-busy-assignments` checkout.

## Progress


- [x] Inspect the linked V07 function boundaries, workload controls and branch status.
- [x] Reproduce the V07 image and reduce the cost of returning busy and assigning values.
- [x] Verify correctness, memory, regression ceilings and gameplay on a fresh build.
- [x] Review the implementation, pin the source revision and test the Pocket fixtures.

## Scope and method


Use the pinned Rust-Z80 compiler, PyBoy 2.9.0 and B01 C harness from the repository root. Focus on `Vm::fixed_pass` in `crates/rgb-vm/src/fixed.rs`. Inspect the linked function entry and try eliminating result copying across calls, reducing live cursor state and simplifying checked slot resolution. Screen bounded groups of up to four variants per idea in disposable builds. Stop an approach if every variant loses against V07, then reassess using linked code. Do not change the workload, ordered implementation, public behavior, 17-instruction quantum, memory checks, oracle or ceilings. Keep fault order, individual equal-value stores, observers and pass timing intact. Add differential cases in `crates/rgb-vm/tests/fixed.rs`.

## Acceptance and validation


The [V07 baseline](../V07/compact.json) measures the extra cost of returning busy at 1,380 SM83 T-cycles versus 616 for C. SET costs 1,864–2,152 and SET_CONST 1,580–1,724. Seek lower costs on all seven targets with no regression on any V07 path or workload. Prioritize a general safe gain over matching C at any cost. Require busy below 1,380 and the sum of six assignment costs below 11,336 with no growth in WRAM, otherwise retain V07. Rebuild the selected ROM independently. Check all 66 Lantern Room frames, CPU stack, fixed-bank space and WRAM. Retain the native interpreter's 169 free bytes. Compare the masked scheduler separately from the full game replay.

Run `cargo test -p rgb-vm --no-default-features --locked --offline` on the host. Use the [pinned environment](../T01/BUILD.md) for `cargo xtask verify-compact-benchmark` and check every result against V07. Run host release tests, formatting, Clippy, `cargo xtask verify verify-generated verify-benchmark`, `sh tools/verify-native.sh` and `cargo xtask verify-target-vm verify-demo verify-viability verify-pressure-plate`. After review, select the verified source and ROM in the VM journal and Pocket manifest. Rebuild fresh fixtures for `cargo xtask verify-pocket verify-pocket-compat`, the Mac console and Xcode. Record attempts, failures, artifact digests, UTC and tool versions in run.json, token availability in token-usage.json and results in PROGRESS.md. Keep binaries and logs in ignored local evidence. Retry using a fresh scratch directory. Leave the V07 branch and primary checkout intact.

## Surprises and Discoveries


V07's linked scheduler returns a full pass result to a second function that only needs the status.

Inline hints made no difference to the ROM. A countdown improved busy at the expense of every instruction. The split assignment decoder helped most when paired with a checked jump using the existing slice. Compact field order also mattered. The best six-path sum fell to 9,184 T-cycles, with all 12 paths below C. Game stack and fixed ROM grew by six and 282 bytes respectively.

## Decision Log


V07 is finished on its own branch. Start a separate V08 record and retain its original performance limits for comparison.

21:01 UTC · Select the build that beat C on all six assignment paths and improved all 12 paths against V07. A variant with a 1,320-cycle busy return still cost more than C for stack-to-stack assignment. The chosen version pays 40 cycles more per busy return and saves 72 cycles per relative operand lookup in copy.

21:03 UTC · Keep the V07 report immutable and check the tighter V08 limits against it. Check resumption with actual assignments as well as pushes. The 16-, 17- and 18-assignment cases verified both sides of the boundary.

21:08 UTC · QA identified a gap in the combined dropped-write test. Check each of the three global store sites separately against physical writes and verify the new trace with the original C oracle. Architecture review found no further changes necessary.

## Outcomes and Retrospective


All 11 local gates passed. See [results](PROGRESS.md). The [run record](run.json) identifies source `35e75c4d519ac3e8d9ddcf461250b2d494aecd25`, the measurements and the independent reviews. Pocket verification passed on freshly rebuilt fixtures. Hosted CI and hardware remain unverified.

Finished 2026-12-11 21:10:45 UTC after 1,116 seconds. Token counts and active time were unavailable.
