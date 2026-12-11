# V06 · Fit copy and stack execution into a Game Boy frame

Started 2026-12-11 17:50:39 UTC in the existing isolated performance checkout on `task/RP12-engine-performance`, clean at `817491429feffdf6ce52f7a6e229815e73857297`. The control is [V05](../V05/PROGRESS.md). The two linked Rust workloads take 153,244 and 179,788 SM83 T-cycles. The unchanged B01 limit is 56,179 each. Reaching it takes 63.3% and 68.8% reductions.

## Progress

- [x] 17:52 UTC · Confirm control, probes, pinned Rust-Z80 and PyBoy inputs.
- [x] 17:59 UTC · Reproduce control and measure interpreter variants.
- [x] 18:03 UTC · Test observable behavior and compare both cartridges, the game and memory use.
- [x] 18:10 UTC · Review, verify the selected production inputs and close the journal.

## Acceptance and method

Use the original scripts, clock calibration, controller samples, 17-instruction slice and scheduler semantics. All reads through observable cartridges must remain ordered. Preserve first errors, state, observer data, physical stores including equal values, and all 66 replay frames. No changes to benchmark workloads, C expectations, budgets or failure controls. Keep gains only if both workloads improve without material regressions or exceeding memory limits. Report failures even when the reproduction check passes.

Start by measuring the reduced cost of moving observation to the point of dispatch. Compare in-loop execution to the current per-instruction result transport. If needed, measure checked access to immutable fixed scripts while leaving observable cartridges on ordered reads. Inspect linked symbols and use uninstrumented full scheduler measurements for the decision. Test compact and extended modes, native parity, seeded and target traces, the demo, viability, Pressure Plate and Pocket fixtures. Keep ROMs and logs in ignored local evidence. Record decisions here and results in the V06 journal.

## Surprises and Discoveries

Moving execution into the loop cut both totals substantially but still exceeded the budget. Reading a checked slice with a sequential cursor brought both under budget. A per-instance accessor linked both decoders. The type-level reader removed the extra ROM cost. Two shared functions initially consumed 139 bytes in the native fixed bank. Moving them into the dispatch bank restored the previous 169-byte margin.

## Decision Log

- 17:52 UTC · Continue the reviewed branch because main predates both V05 and RP12. Use the original C build and pinned Linux CGB oracle. Avoid additional bank pressure in the native build.
- 18:01 UTC · Retain the compact checked cursor for fully mapped immutable scripts. Keep the ordered decoder for other cartridges and as the independent test reference. Select one decoder per cartridge type.
- 18:03 UTC · Retain the candidate after the native, generated, physical store, budget, game and workspace checks passed. Verify the updated production hash separately in Pocket.
- 18:07 UTC · Respond to architecture review by enforcing the fixed-window range in the HAL constructor. Remeasure the final build. The additional check is worth the small cost for a reusable public interface.

## Outcomes and Retrospective

All eleven local gates passed. Copy used 45,804 T-cycles and stack used 40,680. Lantern Room matched 66 frames and used 710 fewer fixed-ROM bytes. Architecture review led to enforcing ROM bounds at construction. The compact decoder should keep running against the ordered reference when adding opcodes. [Results and reproduction](PROGRESS.md) · [Timing and trials](run.json)
