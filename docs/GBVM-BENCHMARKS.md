# GBVM benchmarks · Rust vs C

RGB runs Game Boy Virtual Machine (GBVM) scripts in two Rust interpreters. The compact VM used **27.3% fewer cycles to copy eight words** and **29.4% fewer to push and pop 32 words** than the C VM in GB Studio 4.3.3. The extended Rust VM used **2.34× to 3.84×** the C cycles across 15 workloads. All 15 improved over the previous Rust build.

Which comparison applies to your game?

- **[Compact VM](#compact-vm)** runs a single script from fixed ROM. [Lantern Room](#lantern-room) uses this path.
- **[Extended VM](#extended-vm)** supports all 134 GBVM instructions, multiple script contexts, cartridge banks and native calls. The timing tests cover a subset of those instructions.

These are emulated Game Boy CPU clocks (SM83 T-cycles) in PyBoy 2.9.0. **Lower is better for cycle counts.** A full frame lasts 70,224 cycles. RGB reserves 20% of that time and [budgets 56,179 active cycles](journal/B01/PROGRESS.md#approved-rust-pilot-budgets) for the compact pilot. The results describe these cartridges and scripts. Physical Chromatic timings are still pending.

## Lantern Room

Both versions matched the expected inputs, game state and picture on **all 66 replay frames**. Rust had a lower peak, but C did less work over the whole replay. A lower peak leaves more time for other work on the busiest frame. Both versions ran at the same gameplay pace.

| Active CPU work | C | Compact Rust | Change vs C |
| --- | ---: | ---: | ---: |
| Busiest frame | 6,880 | 6,292 | −8.5% |
| All 66 frames | 159,244 | 275,312 | +72.9% |

The replay starts when the room is ready. It counts game logic, drawing and interrupt handling, excluding time spent waiting for the display. The [budget check](journal/V10/report.json) adds a 64-cycle margin for frame boundaries, bringing the Rust peak to 6,356 cycles.

### Space available to the game

Both cartridges are 128 KiB. The compact build leaves seven whole ROM banks for content. The C build leaves two. These figures include the game, assets and linked runtime.

| Memory | C | Compact Rust |
| --- | ---: | ---: |
| Free bytes in fixed ROM | 910 | 11,816 |
| Linked work RAM (bytes used) | 7,062 | 1,675 |
| Initial gap between static data and CPU stack (bytes) | 714 | 6,517 |
| Smallest observed gap during play (bytes) | 671 | 6,430 |

The last row uses the deepest stack write seen during this replay. Other scripts can use more stack. [Frame and memory data](journal/V10/demo.json) · [Measurement method](journal/B02/METHOD.md#production-replay)

## Compact VM

Each row covers all scheduler calls in one logical frame. The copy script repeats a push, a copy from the stack to a global, and a pop eight times. The stack script pushes 32 words and removes them with one instruction. Both of those scripts need two scheduler calls. The input script waits for the next frame between reads.

| Script or frame | C | Compact Rust | Change vs C |
| --- | ---: | ---: | ---: |
| Copy eight words | 39,568 | 28,784 | −27.3% |
| Push and pop 32 words | 48,020 | 33,888 | −29.4% |
| Read input before wait | 3,144 | 2,676 | −14.9% |
| Read input after wait | 2,840 | 2,616 | −7.9% |
| STOP only | 1,416 | 1,580 | +11.6% |

Rust used fewer cycles for each of the 12 individual operations measured below. Returning to the scheduler can offset those savings. After 17 continuing instructions, a busy return and resumption cost **1,348 cycles in Rust vs 616 in C**. Returning idle on a wait cost 1,640 cycles in Rust vs 1,720 in C.

<details>
<summary>All 12 compact instruction measurements</summary>

| One additional operation | C | Compact Rust | Change vs C |
| --- | ---: | ---: | ---: |
| SET stack to global | 1,732 | 1,660 | −4.2% |
| SET global to global | 1,676 | 1,588 | −5.3% |
| SET stack to stack | 1,860 | 1,732 | −6.9% |
| SET global to stack | 1,804 | 1,660 | −8.0% |
| SET_CONST stack | 1,476 | 1,308 | −11.4% |
| SET_CONST global | 1,408 | 1,236 | −12.2% |
| INPUT_GET stack | 1,492 | 1,264 | −15.3% |
| RAISE code zero | 1,604 | 1,328 | −17.2% |
| INPUT_GET global | 1,424 | 1,036 | −27.2% |
| PUSH_CONST | 1,388 | 948 | −31.7% |
| JUMP over STOP | 1,268 | 688 | −45.7% |
| POP one | 1,572 | 624 | −60.3% |

RAISE with code zero continues execution. Exception delivery remains unmeasured here.

</details>

[Compact measurements](journal/V10/compact.json) · [Bytecode and per-call results](journal/V10/intrinsic.json)

## Extended VM

The current build (V13) uses **38.6% to 65.2% fewer cycles per pass** than [V12](journal/V12/extended.json). All 15 full passes and 11 individual operation costs are below 4× C. The verifier enforces a ceiling of 5× C on each measurement before rounding.

A script containing only STOP takes 4,724 cycles in extended Rust and 1,416 in C. Adding one constant assignment raises those totals to 9,288 and 2,824. The same two instructions take 2,816 cycles in compact Rust.

The tables rank workloads by the extra cycles V13 uses over C. Whole passes include script setup and scheduler return. Nested calls still have the largest gap in cycles, while the switch table has the highest ratio. Each measured pass now fits within 70,224 cycles on its own. A game also needs time for drawing, audio and other work.

| Workload | C | Rust V12 | Rust V13 | Extra vs C | V13 / C |
| --- | ---: | ---: | ---: | ---: | ---: |
| Nested calls | 15,068 | 93,712 | 46,336 | +31,268 | 3.08× |
| Start a child with one argument | 10,152 | 72,720 | 37,752 | +27,600 | 3.72× |
| Signed branches | 10,792 | 85,028 | 36,260 | +25,468 | 3.36× |
| Switch table | 7,332 | 59,924 | 28,144 | +20,812 | 3.84× |
| Far call and return | 6,656 | 46,156 | 25,152 | +18,496 | 3.78× |
| Postfix multiply | 8,064 | 37,828 | 22,664 | +14,600 | 2.81× |
| Indirect write | 5,988 | 53,424 | 19,940 | +13,952 | 3.33× |
| Postfix add | 7,760 | 36,800 | 21,636 | +13,876 | 2.79× |
| Indirect read | 5,988 | 53,424 | 19,820 | +13,832 | 3.31× |
| Postfix divide | 10,284 | 39,236 | 24,072 | +13,788 | 2.34× |
| Direct word copy | 5,908 | 50,280 | 18,532 | +12,624 | 3.14× |
| Switched-bank word read | 3,088 | 30,844 | 11,020 | +7,932 | 3.57× |
| Fixed-bank word read | 3,088 | 30,420 | 10,584 | +7,496 | 3.43× |
| Assign a constant | 2,824 | 22,908 | 9,288 | +6,464 | 3.29× |
| STOP only | 1,416 | 9,852 | 4,724 | +3,308 | 3.34× |

The one-argument child launch used 278 bytes of CPU stack below the entry stack pointer in Rust, down from 354 in V12. C used 59 bytes. With 64 arguments, Rust used 398 bytes, down from 474. These figures exclude the script’s own stack of words. [Launch measurements](journal/V13/launches-memory.json)

<details>
<summary>All 11 extended costs per additional operation</summary>

| One additional operation | C | Rust V12 | Rust V13 | Extra vs C | V13 / C |
| --- | ---: | ---: | ---: | ---: | ---: |
| Postfix multiply | 6,648 | 27,976 | 17,940 | +11,292 | 2.70× |
| Postfix add | 6,344 | 26,948 | 16,912 | +10,568 | 2.67× |
| Postfix divide | 8,868 | 29,384 | 19,348 | +10,480 | 2.18× |
| Near call and return | 3,272 | 19,580 | 8,968 | +5,696 | 2.74× |
| Taken branch | 2,292 | 21,068 | 7,796 | +5,504 | 3.40× |
| Switched-bank word read | 1,672 | 20,992 | 6,296 | +4,624 | 3.77× |
| Indirect write | 1,756 | 17,460 | 6,088 | +4,332 | 3.47× |
| Indirect read | 1,756 | 17,460 | 5,968 | +4,212 | 3.40× |
| Fixed-bank word read | 1,672 | 20,568 | 5,860 | +4,188 | 3.50× |
| Assign a constant | 1,408 | 13,056 | 4,564 | +3,156 | 3.24× |
| Direct word copy | 1,676 | 14,316 | 4,680 | +3,004 | 2.79× |

Each postfix expression loads two signed bytes, performs the arithmetic and stores the result. Multiplication still has the largest gap in cycles. The switched-bank word read fell from 12.56× C to **3.77× C**. Switching banks adds 436 cycles over the fixed-bank read in V13.

</details>

[Extended measurements and bytecode](journal/V13/extended.json) · [Engine changes and memory layout](journal/V13/PROGRESS.md)

## Reproduce the comparison

The reference is [GBVM `bd6f41cc`](../reference/lock.json) from GB Studio 4.3.3. The tables use the [compact V10](../reference/vm-revision) and [extended V13](../reference/extended-revision) builds. The script benchmarks time the scheduler from entry to return with interrupts masked and instruction tracing off. Each side must return the expected status and value. To isolate one additional operation, the harness runs 0, 1, 3 and 7 repetitions with the same setup and readback and checks that the cycle increase is linear.

Prepare the [SM83 compiler, packager and PyBoy](journal/T01/BUILD.md) and the [C reference inputs](../reference/benchmark/README.md). Run these commands from the repository root.

```sh
cargo xtask verify-benchmark verify-compact-benchmark verify-extended-benchmark
cargo xtask verify-demo verify-viability
```

The first command checks the C baseline and prints both instruction comparisons. The second replays Lantern Room and checks the pilot budgets. With default settings, the reports are in `target/compact-benchmark/`, `target/extended-benchmark/` and `target/b02/`.
