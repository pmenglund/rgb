# V12 · Native ROM and CPU stack

The traced native cartridge now has **1,155 bytes free in fixed ROM**, up from 168. Starting a child with one argument touched **354 CPU stack bytes** below the scheduler entry SP, down from 474. Its pass took 72,720 T-cycles, 4.4% less than V11. The other 14 passes and all 11 marginal instruction costs in the [extended comparison](extended.json) stayed the same.

## Where the bytes went

| Bytes | Trace before | Trace after | Timing before | Timing after |
| --- | ---: | ---: | ---: | ---: |
| Fixed ROM free | 168 | 1,155 | 2,607 | 3,256 |
| Static WRAM extent | 6,884 | 6,884 | 6,773 | 6,773 |
| ROM initialization data | 308 | 0 | 308 | 0 |
| Bank 1 dispatch used | 14,794 | 15,571 | 14,570 | 15,347 |
| Bank 9 dialog used | 7,841 | 8,208 | 7,825 | 8,187 |
| Bank 10 audio used | 10,829 | 11,162 | 1,582 | 1,582 |

The fixed extent ends at the ELF initializer load address plus its byte count. This includes one padding byte omitted by the packager in the V11 trace build. All eight overlays fit. Bank 1 now has the least space in the traced build, with 813 bytes left. The total cartridge size remains 256 KiB.

The native bridge initializes all 16 context records, the active index and the bank shadow pointer directly in WRAM. In a separate PyBoy check, filling the 308-byte allocation with 0xA5, 0x5A or zero at main gave the same 306 zero bytes and 0xFF90 pointer at clock_check. The dialog cell writer, modal input reader and wait predicate now share bank 9 with their callers. The private tracker row reader shares bank 10 with its callers. Mapper switches and the native ABI bridge remain resident. The timing image omits the tracker update loop.

## Child launches

| Arguments | V11 T-cycles | V12 T-cycles | V11 stack bytes | V12 stack bytes |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 70,572 | 67,372 | 474 | 354 |
| 1 | 76,056 | 72,720 | 474 | 354 |
| 4 | 91,428 | 87,732 | 474 | 354 |
| 5 | 96,552 | 96,504 | 474 | 474 |
| 16 | 152,916 | 152,868 | 474 | 474 |
| 64 | 398,868 | 398,820 | 474 | 474 |

BEGIN_THREAD selects a four-word or 64-word scratch buffer at dispatch. Staging the complete list before writing preserves sources that alias the handle or the destination stack. Tests cover both sides of the threshold, a full stack, overflow, invalid indices and truncated input.

The timing driver measures one pass of a parent and child in PyBoy. Only the final argument carries the sentinel value. Deliberately reading the previous slot failed at 4, 5 and 64 arguments. Plain and complementary-marker runs agree, with entry SP at 57,320. The numbers cover observed writes in these programs. The maximum observed in the six-case sweep is still 474 bytes. No general stack bound follows from these tests.

## Reproduction

Use the [target environment](../../../reference/benchmark/README.md) with `cargo xtask verify-extended-benchmark` and `sh tools/verify-native.sh`. The first rebuilds the untraced cartridge and checks the [launches](launches-memory.json) against the selected record. The second checks parity, coverage and the [trace build](native-memory.json). Run `cargo xtask verify` on the host for comparisons with the [V11 launches](before-launches.json) and [V11 trace build](before-native.json). The native coverage check retained 134 of 134 defined opcodes across the emulator evidence. Both game replays reproduced V10, as did the compact timing report. The Pocket scripted and compatibility suites passed with fresh fixtures. See the [plan](plan.md) and [run record](run.json) for the other controls and rejected variants. ROMs and disassembly stay local. Hosted CI and hardware remain unverified.

Architecture review identified a future field initialization risk. The initializer now zeros the entire allocation and uses an exhaustive field pattern. A disposable build with an added field failed at that pattern with E0027. Both normal ROMs remained byte-identical and passed the native and timing checks again. QA found no further issues.
