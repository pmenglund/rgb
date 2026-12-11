# V07 · Compact GBVM variable access

The compact Rust VM now beats the C scheduler on copying eight words, both input frames and the stack workload. All eleven [local gates](report.json) pass. Lantern Room matches all 66 replay frames. The largest remaining instruction gap is a stack-to-stack assignment at 292 T-cycles over C.

## Scheduler and game

The [V06 control](control.json) reproduced the previous linked image. Measurements use the pinned Rust-Z80 compiler and PyBoy 2.9.0. Each entry is an SM83 T-cycle count. Smaller is better.

| Workload | C | V06 | V07 | Reduction from V06 |
| --- | ---: | ---: | ---: | ---: |
| Copy eight words | 39,568 | 45,804 | 34,748 | 24.1% |
| Input before wait | 3,144 | 4,528 | 2,968 | 34.5% |
| Input after wait | 2,840 | 4,224 | 2,780 | 34.2% |
| Push and pop 32 words | 48,020 | 40,680 | 39,904 | 1.9% |
| Stop | 1,416 | 1,740 | 1,592 | 8.5% |
| Lantern activation, frame 38 | 6,880 | 7,896 | 6,808 | 13.8% |

The [scheduler measurements](intrinsic.json) include both calls when a pass returns busy. Copy takes 24,376 + 10,372 cycles and stack takes 20,556 + 19,348, leaving 21,431 and 16,275 cycles in the 56,179-cycle budget. The [game replay](demo.json) measures a different quantity, active work over physical frames with interrupts enabled. Frame 38 peaks at 6,808 with an upper bound of 6,872. Only frames 37–39 changed. Total active work over all 66 frames fell from 306,224 to 304,336 cycles (0.62%). The C game used 159,244 across the same replay. Most frames saw no benefit from faster assignments.

## Instruction costs ranked by Rust minus C

The [sweep](compact.json) isolates one more execution of each operation, including dispatch. It checks 0, 1, 3 and 7 repeats with fixed setup and readback. Positive differences are remaining costs above C.

| Path | C | V06 | V07 | V07 − C |
| --- | ---: | ---: | ---: | ---: |
| SET stack to stack | 1,860 | 3,504 | 2,152 | +292 |
| SET stack to global | 1,732 | 3,376 | 2,008 | +276 |
| SET_CONST stack | 1,476 | 2,432 | 1,724 | +248 |
| SET global to stack | 1,804 | 3,368 | 2,008 | +204 |
| SET global to global | 1,676 | 3,240 | 1,864 | +188 |
| SET_CONST global | 1,408 | 2,304 | 1,580 | +172 |
| INPUT_GET stack | 1,492 | 2,612 | 1,488 | -4 |
| RAISE code zero | 1,604 | 1,696 | 1,580 | -24 |
| JUMP over STOP | 1,268 | 1,184 | 1,116 | -152 |
| INPUT_GET global | 1,424 | 2,484 | 1,188 | -236 |
| PUSH_CONST | 1,388 | 1,144 | 1,128 | -260 |
| POP one | 1,572 | 796 | 836 | -736 |

Returning busy and resuming costs 1,380 cycles in Rust versus 616 in C, down from 1,536 in V06. IDLE is 1,780 versus 1,720, down from 2,044. This makes busy resumption worth investigating for long scripts, alongside SET and SET_CONST. The exact breakdown for copy is eight repetitions of PUSH_CONST, SET stack to global and POP, plus one busy resumption and STOP. Faster pushes and pops outweigh the remaining SET gap.

## Implementation and memory

The fixed-ROM scheduler resolves each variable to a bounds-checked word reference. Copy reads the source before validating the destination. Input checks its destination before the controller number and handles controller zero directly. Observer records are constructed after a write, when stack depth is still unchanged. The compiler can omit the record in an unobserved build. Neither the ordered interpreter nor the extended banked interpreter uses this shortcut.

[Linked call probes](run.json) counted 16 commits for copy, 2 for input and 32 for stack. Every instrumented pass retained its uninstrumented timing and result. Cycle counts include callees and overlap. Reordering short operations ahead of assignments helped jumps and zero-code exception skips. The fastest of four finalists on copy took 34,428 cycles but increased JUMP from 1,184 to 1,264. The selected build improves 11 of 12 paths over V06. POP alone costs 40 more than V06 and remains 736 below C.

| Resource in bytes | V06 | V07 |
| --- | ---: | ---: |
| Lantern Room occupied fixed ROM | 4,867 | 4,431 |
| Linked game WRAM | 1,675 | 1,675 |
| Deepest observed game CPU stack write below initial SP | 92 | 84 |
| Game stack clearance above linked data | 6,425 | 6,433 |
| Deepest observed copy or stack write below $E000 | 65 | 58 |

The production game has 11,953 fixed-bank bytes free and seven empty banks. The CPU stack measurements are observed high-water marks for these runs. The VM operand stack stays at 64 words. The separate native build still has 169 bytes free in its fixed bank. [Test cartridge layout](target-layout.json) · [ROM identities](roms.json)

## Reproduction

Use the [pinned toolchain](../T01/BUILD.md) and [benchmark settings](../../../reference/benchmark/README.md#compact-instruction-costs). Run host tests with the host compiler and target checks with the pinned compiler first on PATH.

```sh
cargo xtask verify verify-benchmark verify-generated
cargo test --locked --offline --release --no-default-features -p rgb-vm -p rgb-target
cargo clippy -p rgb-vm --all-targets --no-default-features --locked --offline -- -D warnings
sh tools/verify-native.sh
cargo xtask verify-compact-benchmark verify-target-vm verify-demo verify-viability verify-pressure-plate
export RGB_POCKET_FIXTURES="$(mktemp -d)/pocket/fixtures"
sh tools/pocket/build-fixtures.sh "${RGB_POCKET_FIXTURES%/fixtures}"
cargo xtask verify-pocket verify-pocket-compat
```

All 19 compact VM and target tests passed in debug and release. Generated comparisons matched 32 programs across 830 instructions and 90 core programs. Both target scripts matched the C traces. Fault injection caught missing writes, including equal-value stores. Both game replays passed. The new benchmark reproduced the selected measurements with both a cached C build and a fresh offline build. It rejected a changed copy script and the slower V06 image.

QA review added a busy-boundary test for jumps below and above the mapping, plus the exact end of the script. The offline CI fixture build now checks the rebuilt benchmark ROM against the digest in the selected compact report. The host tests check the selected report against the V07 limits and the intrinsic image. The digest check accepted the clean image locally and rejected a modified image. The emulator sweep runs separately.

Architecture and QA review also identified unfinished report links. This journal, the [plan](plan.md) and the usage record close those gaps. The production manifest names source commit `806618434caa8088822618a8929530818a0f896a`. Pocket passed the scripted checks, 14 compatibility cases, the Mac console and 10 Xcode tests with the new Lantern Room and unchanged Pressure Plate images.

These results apply to games using the compact fixed-ROM GBVM path. Pressure Plate and Lost Raven run their own game logic. [Pocket host performance](../RP12/PROGRESS.md) is measured separately. Hardware and hosted CI remain untested for V07. Keep ROMs, toolchains and emulator logs local. [Run details](run.json) · [Usage record](token-usage.json)
