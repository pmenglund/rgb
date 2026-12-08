# V04 · Fetch two-byte operands

Started 2026-12-08T15:44:42Z from the committed script-start fix `d2fe76a`. Copying eight words cost 215,368 T-cycles. The stack workload cost 262,692. B02 found that both spent 53% of their time fetching individual bytes.

- [x] Read a two-byte operand in one checked operation on a fixed script. Other cartridges must retain ordered reads, bank mapping and the exact first unavailable address. Decode only operands required by the instruction, and preserve VM state on error.
- [x] Compare host and target traces, repeat the 66-frame game replay, rerun all four benchmarks and inspect the linked code. Retain the change only if the heavy workloads improve with passing behavior checks. Keep the 56,179-cycle limit.
- [x] Obtain architecture and QA review, record results and commit separately.

[Startup baseline](../V03/PROGRESS.md) · [Per-byte profile](../B02/PROFILE.md) · [Step log](PROGRESS.md)
