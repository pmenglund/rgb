# GBVM benchmarks · Rust vs C

RGB runs Game Boy Virtual Machine (GBVM) scripts in two Rust interpreters. The compact VM used **27.3% fewer cycles to copy eight words** and **29.4% fewer to push and pop 32 words** than the C VM in GB Studio 4.3.3. The extended Rust VM used more cycles than C in all 15 workloads tested. Nested calls had the largest gap at **78,644 extra cycles**.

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

A script containing only STOP costs 9,852 cycles in extended Rust vs 1,416 in C. Adding one constant assignment raises those totals to 22,908 and 2,824. For comparison, the same assignment followed by STOP takes **2,816** cycles in compact Rust.

The table ranks complete scheduler passes by extra Rust cycles. The timings include any setup instructions in the script and the cost of finishing the pass. The ratio divides Rust cycles by C cycles. The first three Rust passes each exceed the time available in one full Game Boy frame, even before adding rendering.

| Workload | C | Extended Rust | Extra cycles | Rust / C |
| --- | ---: | ---: | ---: | ---: |
| Nested calls | 15,068 | 93,712 | +78,644 | 6.22× |
| Signed branches | 10,792 | 85,028 | +74,236 | 7.88× |
| Start a child with one argument | 10,152 | 72,720 | +62,568 | 7.16× |
| Switch table | 7,332 | 59,924 | +52,592 | 8.17× |
| Indirect read | 5,988 | 53,424 | +47,436 | 8.92× |
| Indirect write | 5,988 | 53,424 | +47,436 | 8.92× |
| Direct word copy | 5,908 | 50,280 | +44,372 | 8.51× |
| Far call and return | 6,656 | 46,156 | +39,500 | 6.93× |
| Postfix multiply | 8,064 | 37,828 | +29,764 | 4.69× |
| Postfix add | 7,760 | 36,800 | +29,040 | 4.74× |
| Postfix divide | 10,284 | 39,236 | +28,952 | 3.82× |
| Switched-bank word read | 3,088 | 30,844 | +27,756 | 9.99× |
| Fixed-bank word read | 3,088 | 30,420 | +27,332 | 9.85× |
| Assign a constant | 2,824 | 22,908 | +20,084 | 8.11× |
| STOP only | 1,416 | 9,852 | +8,436 | 6.96× |

The one-argument child launch wrote as far as 354 bytes below the stack pointer at scheduler entry in Rust vs 59 bytes in C. With 64 arguments, the Rust measurement rose to 474 bytes. This measures the processor stack separately from the script's own stack of words. [Launch measurements](journal/V12/launches-memory.json)

<details>
<summary>All 11 extended costs per additional operation</summary>

| One additional operation | C | Extended Rust | Extra cycles | Rust / C |
| --- | ---: | ---: | ---: | ---: |
| Postfix multiply | 6,648 | 27,976 | +21,328 | 4.21× |
| Postfix add | 6,344 | 26,948 | +20,604 | 4.25× |
| Postfix divide | 8,868 | 29,384 | +20,516 | 3.31× |
| Switched-bank word read | 1,672 | 20,992 | +19,320 | 12.56× |
| Fixed-bank word read | 1,672 | 20,568 | +18,896 | 12.30× |
| Taken branch | 2,292 | 21,068 | +18,776 | 9.19× |
| Near call and return | 3,272 | 19,580 | +16,308 | 5.98× |
| Indirect read | 1,756 | 17,460 | +15,704 | 9.94× |
| Indirect write | 1,756 | 17,460 | +15,704 | 9.94× |
| Direct word copy | 1,676 | 14,316 | +12,640 | 8.54× |
| Assign a constant | 1,408 | 13,056 | +11,648 | 9.27× |

Each postfix expression loads two signed bytes, performs the arithmetic and stores the result. The multiply row has the largest extra cost per repetition. Switching ROM banks adds just 424 cycles to the Rust word read. The fixed-bank read already costs 18,896 cycles more than C.

</details>

[Extended measurements and bytecode](journal/V12/extended.json) · [Native memory layout](journal/V12/PROGRESS.md)

## Reproduce the comparison

The reference is [GBVM `bd6f41cc`](../reference/lock.json) from GB Studio 4.3.3. The tables use the [compact V10](../reference/vm-revision) and [extended V12](../reference/extended-revision) builds. The script benchmarks time the scheduler from entry to return with interrupts masked and instruction tracing off. Each side must return the expected status and value. To isolate one additional operation, the harness runs 0, 1, 3 and 7 repetitions with the same setup and readback and checks that the cycle increase is linear.

Prepare the [SM83 compiler, packager and PyBoy](journal/T01/BUILD.md) and the [C reference inputs](../reference/benchmark/README.md). Run these commands from the repository root.

```sh
cargo xtask verify-benchmark verify-compact-benchmark verify-extended-benchmark
cargo xtask verify-demo verify-viability
```

The first command checks the C baseline and prints both instruction comparisons. The second replays Lantern Room and checks the pilot budgets. With default settings, the reports are in `target/compact-benchmark/`, `target/extended-benchmark/` and `target/b02/`.
