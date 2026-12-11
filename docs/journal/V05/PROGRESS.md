# V05 · Checked GBVM instruction fetch

The SM83 spent **10.7% fewer active cycles** in Lantern Room's busiest frame. All 66 frames still matched the original C game, with no missed gameplay frames. Copy and stack improved, but both remain over the 56,179-cycle budget. [Gate report](report.json) · [Pocket measurements](../RP12/PROGRESS.md)

## Cartridge CPU

The control is the V04 interpreter from `7e87ffd`. The production cartridge and the four linked bytecode workloads ran on the pinned Rust-Z80 toolchain and PyBoy 2.9.0. These are emulated Game Boy T-cycles. Host CPU usage and Pocket history costs are measured separately. Smaller numbers are better.

| Workload | C | V04 | V05 | Reduction from V04 |
| --- | ---: | ---: | ---: | ---: |
| Lantern activation, frame 38 | 6,880 | 15,804 | 14,108 | 10.7% |
| Stop | 1,416 | 4,452 | 3,992 | 10.3% |
| Copy eight words | 39,568 | 172,936 | 153,244 | 11.4% |
| Input before wait | 3,144 | 12,604 | 11,148 | 11.6% |
| Input after wait | 2,840 | 12,756 | 11,404 | 10.6% |
| Push and pop 32 words | 48,020 | 206,116 | 179,788 | 12.8% |

The upper bound for frame 38 fell from 15,868 to 14,172 cycles. The copy workload now requires 2.73 times the budget and the stack workload 3.20 times the budget. Both still need more work. The compact VM powers Lantern Room. The native Rust Pressure Plate and Lost Raven games do not use this interpreter. The full banked interpreter shares the opcode read and passed its compatibility checks. These cycle savings apply to the measured builds.

## Memory

| Lantern Room resource | V04 | V05 |
| --- | ---: | ---: |
| Occupied fixed ROM bytes | 5,747 | 5,577 |
| Linked WRAM bytes | 1,675 | 1,675 |
| Deepest observed stack write below initial SP, bytes | 139 | 137 |
| Clearance above linked data, bytes | 6,378 | 6,380 |

The 128 KiB cartridge still has seven empty banks. The stack figure records the deepest write seen with two independent markers. Other programs may use more stack. The fixed bank now has 10,807 bytes free. [Game measurements](demo.json) · [Script measurements](intrinsic.json) · [Test layout](target-layout.json)

## Why it helped

On the control, calls to the byte and word readers accounted for 84,192 of 172,936 cycles on copy and 99,584 of 206,116 on stack. Dispatch now reads the opcode directly at the checked program counter before constructing the operand stream. Copy calls the separate byte helper eight times instead of 33. The opcode work moved into dispatch, so the helper counts alone overstate the savings. The full measurements above include it.

A fixed script lies entirely in the first 16 KiB. Subtracting its origin with 16-bit wrap maps an earlier address beyond the slice. Any address in a switched window is already past its end. The slice bounds check therefore handles both cases. Each ordered read still reports the first missing address. All 32,768 ROM addresses were checked at three origins and two requested banks. Cartridge reads with observable side effects remain ordered.

Inline hints alone produced the same timings. Two individual byte lookups for each word cost more than the retained slice match. A trial that changed both operand error paths failed the independent stack-marker check and was dropped. [Run record and call counts](run.json)

## Verification and reproduction

With the [host dependencies](../../../compatibility/rgb-pocket/README.md) and pinned reference archives, run `cargo xtask verify verify-benchmark` and `cargo test --locked --offline -p rgb-vm --no-default-features`. Set `RGB_ORACLE_DIR` to the reviewed Linux oracle pair, including its CGB subdirectory, for `cargo xtask verify-generated` and the native parity check. The local macOS CGB build has no registered digest. The verifier rejected it as expected. The C reference allowlist and expected behavior stayed unchanged.

With the [target toolchain](../T01/BUILD.md) and pinned PyBoy, run the following from the repository root.

```sh
cargo xtask verify-target-vm verify-demo verify-viability verify-pressure-plate
sh tools/verify-native.sh
```

The viability command passes when it reproduces the documented result, including both failed thresholds. Game and trace ROM identities changed, so the [new build record](roms.json) is separate from [V04](../V04/roms.json). Both boot frame numbers and the P01 gameplay oracle are unchanged. Select a fresh Pocket fixture directory for the new production ROM. ROMs, ELF files, local compiler output and raw captures remain private. The changes are original Rust using the existing checked cartridge interface. No new upstream implementation, dependency or hardware test was used.

## Local review

The V05 measurement window ran from 17:00:32 to 17:13:35 UTC on 2026-12-11 (783 seconds). It overlaps RP12. Active time and [token use](token-usage.json) were unavailable. The VM source commit is `ff2267bc0a8b`. The Pocket manifest identifies that commit and the selected V05 production image. The fixture and native console checks ran again with the new game.

The generated checks matched 32 programs across 830 instructions and 90 core programs. Native parity, both target scripts, the original fault controls, the C baseline and both game replays passed. Pocket passed the scripted suite, 14 compatibility checks, the Mac console and ten Xcode tests. Architecture review confirmed the bounds and read order, and identified missing reproduction and timing records. This report and the [machine-readable results](run.json) supply them. Hosted CI and physical hardware remain unverified.
