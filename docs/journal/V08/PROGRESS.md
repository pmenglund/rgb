# V08 · Compact GBVM assignments and busy passes

All 12 measured instruction paths ran faster than C on the linked SM83 build. Busy resumption improved only slightly, from 1,380 to 1,360 T-cycles, leaving 744 cycles above C. STOP also remains more expensive. The 66 Lantern Room replay frames matched the original C game, and all eleven [local gates](report.json) passed.

## Workload measurements

The [V07 benchmark build](../V07/PROGRESS.md) reproduced byte for byte before the trials. Each row measures SM83 T-cycles in PyBoy 2.9.0. Lower values are better.

| Workload | C | V07 | V08 | Reduction from V07 |
| --- | ---: | ---: | ---: | ---: |
| Copy eight words | 39,568 | 34,748 | 28,808 | 17.1% |
| Push and pop 32 words | 48,020 | 39,904 | 33,912 | 15.0% |
| Input before wait | 3,144 | 2,968 | 2,688 | 9.4% |
| Input after wait | 2,840 | 2,780 | 2,628 | 5.5% |
| STOP | 1,416 | 1,592 | 1,592 | 0% |
| IDLE | 1,720 | 1,780 | 1,652 | 7.2% |
| Busy return and resumption | 616 | 1,380 | 1,360 | 1.4% |
| Lantern activation, frame 38 | 6,880 | 6,808 | 6,596 | 3.1% |

The [scheduler workloads](intrinsic.json) mask interrupts and include every scheduler pass. Copy took 20,128 + 8,680 cycles. Stack took 17,476 + 16,436. The [game replay](demo.json) counts all active work with interrupts enabled. Lantern activation had an upper bound of 6,660 cycles against the 56,179-cycle budget. Total Rust active time across the replay fell from 304,336 to 304,012 cycles, a 0.11% improvement. Twelve frames used up to 36 additional active cycles each. The C game used 159,244 active cycles in total. This result applies to the compact fixed-ROM interpreter. Games using ordered reads, the extended interpreter or independent game logic do not run this path.

## Individual instructions

The [sweep](compact.json) ranks each path by the cost of one more instruction including dispatch. Negative differences favor Rust. The unweighted sum across all six assignment paths fell from 11,336 to 9,184 cycles (19.0%). Actual gains depend on the mix of operations in a game.

| Instruction | C | V07 | V08 | V08 − C |
| --- | ---: | ---: | ---: | ---: |
| SET stack to global | 1,732 | 2,008 | 1,660 | -72 |
| SET global to global | 1,676 | 1,864 | 1,588 | -88 |
| SET stack to stack | 1,860 | 2,152 | 1,732 | -128 |
| SET global to stack | 1,804 | 2,008 | 1,660 | -144 |
| SET_CONST stack | 1,476 | 1,724 | 1,308 | -168 |
| SET_CONST global | 1,408 | 1,580 | 1,236 | -172 |
| INPUT_GET stack | 1,492 | 1,488 | 1,264 | -228 |
| RAISE code zero | 1,604 | 1,580 | 1,328 | -276 |
| INPUT_GET global | 1,424 | 1,188 | 1,036 | -388 |
| PUSH_CONST | 1,388 | 1,128 | 948 | -440 |
| JUMP over STOP | 1,268 | 1,116 | 688 | -580 |
| POP one | 1,572 | 836 | 624 | -948 |

The interpreter dispatches on the opcode it already read, and slice patterns check operand lengths. SET resolves its source before the destination. SET_CONST takes its immediate value directly. Jumps reuse the mapping already in the loop, leaving an unmapped target to fault on its next fetch. Moving compact stack depth nearer the program counter reduces the cost of resolving relative slots with the pinned compiler. The extended VM retains its original field order. No unsafe access or additional VM state is needed.

The [linked call counts](run.json) show all 16 word writes during copy, both input writes and all 32 stack writes. The copy workload spent 3,264 cycles in 16 slot lookups, down from 3,840. The caller and callee timing measurements overlap. Instructions are still grouped into passes of at most 17. An additional C and Rust check runs 16, 17 and 18 assignments to verify the boundary independently of the push workload. Instruction 17 changes the source and 18 copies its new value. Both runtimes reproduced the expected value and timing on each side of the boundary. A disposable trial with an incorrect constant at instruction 17 was rejected on readback.

## Memory and tradeoffs

| Resource in bytes | V07 | V08 |
| --- | ---: | ---: |
| Occupied fixed ROM in Lantern Room | 4,431 | 4,713 |
| Game WRAM | 1,675 | 1,675 |
| Deepest observed CPU stack write below initial SP in the game | 84 | 90 |
| Observed game stack clearance | 6,433 | 6,427 |
| Deepest observed CPU stack write below $E000 in copy and stack | 58 | 66 |

The faster dispatch uses 282 more fixed-bank bytes and six more observed stack bytes in the game. The game still has 11,671 free fixed-bank bytes and seven empty banks. Stack markers measure the deepest write seen on these inputs. The independent native build still has 169 fixed-bank bytes free. [ROM identities](roms.json) · [Test layout](target-layout.json)

## Verification and reproduction

Use the [pinned compiler](../T01/BUILD.md) and [benchmark settings](../../../reference/benchmark/README.md#compact-instruction-costs). Run host commands with the host compiler and target commands with the pinned compiler first on PATH.

```sh
cargo xtask verify verify-generated verify-oracle verify-benchmark
cargo test --locked --offline --release --no-default-features -p rgb-vm -p rgb-target
cargo clippy -p rgb-vm --all-targets --no-default-features --locked --offline -- -D warnings
sh tools/verify-native.sh
cargo xtask verify-compact-benchmark verify-target-vm verify-demo verify-viability verify-pressure-plate
export RGB_POCKET_FIXTURES="$(mktemp -d)/pocket/fixtures"
sh tools/pocket/build-fixtures.sh "${RGB_POCKET_FIXTURES%/fixtures}"
cargo xtask verify-pocket verify-pocket-compat
```

The compact VM and target passed 20 tests in debug and release. Generated comparisons matched 32 programs across 830 instructions and 90 core programs. All four dropped-store controls failed at the expected opcode. The host checks require V08 to preserve all V07 limits and reject a return to V07 speeds.

QA review found that a combined fault could fail at INPUT_GET before testing either assignment branch. The [equal-assignment C trace](equal-assignments.json) starts with global 7 already equal to 16. SET_CONST writes 16 to it, then SET copies the same word to itself. Each instruction must write both bytes. The verifier now rejects a missing equal-value store independently for each assignment and INPUT_GET. Architecture review found no issues with the field order, checked jump, or assignment split.

Pocket verified both production fixtures from source commit `35e75c4d519ac3e8d9ddcf461250b2d494aecd25`. The scripted suite, 14 compatibility cases, Mac console and 10 Xcode tests passed.

Hardware, hosted CI and cloud validation remain pending. Local ROMs, disassembly and emulator output stay outside the repository. [Plan](plan.md) · [Run record](run.json) · [Usage](token-usage.json)
