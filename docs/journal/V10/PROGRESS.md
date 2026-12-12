# V10 · Compact scheduler entry and return

The compact interpreter now checks a completed context once, before requesting a mapping or entering either decoder. A completed script returns Done without remapping its bytes or sending another STOP event. The extended scheduler retains its independent logic for other runnable contexts.

| SM83 T-cycles | C | V09 | V10 |
| --- | ---: | ---: | ---: |
| Busy return and resumption | 616 | 1,360 | 1,348 |
| STOP | 1,416 | 1,592 | 1,580 |
| IDLE | 1,720 | 1,652 | 1,640 |
| Copy eight words | 39,568 | 28,808 | 28,784 |
| Stack workload | 48,020 | 33,912 | 33,888 |
| Input before wait | 3,144 | 2,688 | 2,676 |
| Input after wait | 2,840 | 2,628 | 2,616 |

Each pass saved 12 cycles. The [sweep](compact.json) reproduced all 12 instruction costs. The largest remaining scheduler gap is 732 cycles for a busy return. Moving the completion check changed the linked register allocation. The wrapper now uses five local stack bytes instead of seven. Changing the order of the public pass variants saved more in the microbenchmark but took six fixed bytes from the extended build.

[Lantern Room](frames.json) fell from 281,872 to 275,312 active cycles over 66 frames, with a 6,292-cycle peak. The probe attributed only 72 of the 6,560 saved cycles to the interior of fixed_pass. Most of the change came outside that function in this linked image. Treat this as a build-specific gain. The C game used 159,244 active cycles. Pressure Plate stayed at 341,128. The two games retained identical gameplay writes and timings by frame. Lantern fixed ROM dropped by 17 bytes to 4,568, observed stack by three to 87, and WRAM held at 1,675. The native build still has 169 fixed bytes free.

Run `cargo xtask verify-compact-benchmark verify-frame-benchmark verify-target-vm verify-demo verify-viability` with the [pinned compiler](../T01/BUILD.md). The updated host gate rejects a return to each prior pass cost. Both decoders also exercise STOP as the 17th and 18th instruction, a second call with no usable mapping, then a restart with IDLE and STOP. [Run](run.json) · [Plan](plan.md) · [All local gates](report.json)

Hosted CI and physical hardware remain unverified. All ROMs and disassembly stay local.

QA found no actionable issues in the completion guard, boundary test or tighter limits. Both rebuilt Pocket fixtures, the scripted and compatibility suites, Mac console and ten Xcode tests passed.
