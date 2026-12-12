# V13 · Extended GBVM performance

The slowest of 15 complete scheduler passes now costs **3.84× C** (switch table). The largest of 11 ratios for one additional operation is **3.77× C** (switched-bank word read). The [comparison tables](../../GBVM-BENCHMARKS.md#extended-vm) show every row alongside V12. All 26 measurements improved. The [verifier](../../../tools/benchmark-extended.py) compares each integer cycle count with five times the corresponding C count, in addition to checking V11 ceilings and the selected build.

## What changed

The scheduler selects each runnable context once per time slice and checks for termination after each instruction. A native pass calls the observer on the committed step and returns only its outcome to the scheduler. With tracing disabled the compiler can discard the rest of the step. Calls, returns, direct and indirect transfers and ROM reads share the first dispatch. STOP finishes before input and operand setup.

The MBC5 adapter reads a word with one bank selection when both bytes share a window. Fixed ROM can supply a whole operand block in one checked read. A cartridge with observable reads uses the ordered decoder. Invalid operands, incomplete instructions, window boundaries and stack aliases still take their checked paths. See the [experiment record](record.md) for the intermediate timings.

## Results

The [untraced image](extended.json) leaves 2,844 fixed ROM bytes free, down from 3,256. The [traced image](native-memory.json) leaves 1,177, up from 1,155. Static WRAM usage stayed at 6,773 and 6,884 bytes respectively. The [launch probes](launches-memory.json) measured 278 bytes of CPU stack for 0, 1 and 4 arguments and 398 bytes for 5, 16 and 64. Each saved 76 bytes relative to V12.

The C control, independent native parity checks and combined emulator coverage of 134 defined opcodes passed. The V10 compact measurements, Lantern Room and Pressure Plate replays, and Pocket compatibility checks reproduced locally. The 26 timings cover selected scripts and operations in PyBoy. They do not establish a timing bound for every GBVM instruction or physical hardware.

## Reproduce

Use the [pinned environment](../../../reference/benchmark/README.md#extended-scheduler-and-instruction-costs). Run `cargo xtask verify` on the host, then `cargo xtask verify-extended-benchmark verify-compact-benchmark verify-frame-benchmark` and `sh tools/verify-native.sh` with the SM83 compiler. The [run record](run.json) lists additional checks and [the plan](plan.md) records scope. Only reports and source changes are included. ROMs and disassembly remain local. Hosted CI and hardware tests are pending.

## Independent review

Architecture review found no actionable issues. QA found two gaps in repeatable coverage for mapper restoration and instruction operands crossing the ROM window. Seven target probes now check bank 3 on return, including error cases with a seeded destination and a far call into a split SET_CONST. Temporary builds without restoration, without restoration on errors, or without the fixed block length check each failed the corresponding probe. The original build reproduced the same timing and memory reports after those tests were added.
