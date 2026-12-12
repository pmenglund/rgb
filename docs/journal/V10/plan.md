# V10 · Compact scheduler entry and return


A busy return after 17 instructions costs 1,360 T-cycles and STOP costs 1,592. The B01 C costs are 616 and 1,416. Inspect linked entry and exit code and simplify the control flow of Vm::fixed_pass in crates/rgb-vm/src/fixed.rs. A smaller result or fewer values live across the loop may reduce prologue and return costs. Preserve all callbacks, PC and error behavior, equal writes and the 17-instruction scheduler quantum.

## Progress


- [x] Inspect the previous commit and locate the pinned inputs.
- [x] Measure the control and implement the change.
- [x] Rebuild, check behavior and record the results.
- [x] Review, resolve findings and commit locally.

## Validation and acceptance


Reduce both costs with no slower V08 marginal instruction or compact workload, no additional WRAM and a passing V09 shared frame replay. Check the existing assignment and push boundaries, add targeted observer tests and confirm the unmodified extended interpreter still passes native parity. Rebuild before selecting the production ROM. Use the pinned SM83 Rust compiler from [T01](../T01/BUILD.md), the B01 C benchmark, the approved Linux oracle pair and PyBoy 2.9.0. T-cycles count emulated CPU clocks. From the repository root run host formatting, Clippy and `cargo xtask verify`, then put the target compiler first on PATH and run

    cargo xtask verify-compact-benchmark verify-frame-benchmark verify-demo verify-target-vm verify-viability

Use fresh temporary builds for retries. Try at most four variants per hypothesis before inspecting the linked output and deciding whether to continue. Keep only verified results. Keep ROMs and raw traces local. Record commands, timings, rejected changes and review in run.json and PROGRESS.md.

## Decision Log


Use the preceding local stage as the control. Keep earlier evidence and compatibility expectations intact.

Keep the shared compact completion guard. It benefits both scheduler paths without changing the extended build or public layout.

## Surprises and Discoveries


Reproduced V09 from the pinned sources. Splitting the mapping arguments cost 88 extra busy cycles. A preparatory slice failed lifetime checking before a corrected variant proved slower. Reordering pass variants saved 20 busy cycles but left only 163 native fixed bytes. The shared completion guard reduced all three measured pass costs by 12.

## Outcomes and Retrospective


All 12 marginal paths held steady. Busy, STOP and IDLE improved to 1,348, 1,580 and 1,640 T-cycles. All 11 local gates passed.


Baseline `2ac8c636157c4da037e2f6f724eefa3ad1b1ea3e` on the preceding stage. Started 20261212T014253Z UTC.

Finished 2026-12-12T01:50:26+00:00 UTC.
