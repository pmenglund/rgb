# V06 · Copy and stack now fit in one frame

All eleven [local gates](report.json) passed. The compact GBVM ran both workloads within the original 56,179 T-cycle budget and matched the C game across all 66 replay frames. The busiest frame in Lantern Room used 7,896 active cycles, with an upper bound of 7,960.

## Cartridge CPU

These are emulated SM83 T-cycles on the pinned Rust-Z80 build and PyBoy 2.9.0. Smaller numbers are better. [V05](../V05/PROGRESS.md) was reproduced byte for byte before the experiments.

| Workload | Original C | V05 | V06 | Reduction from V05 |
| --- | ---: | ---: | ---: | ---: |
| Copy eight words | 39,568 | 153,244 | 45,804 | 70.1% |
| Push and pop 32 words | 48,020 | 179,788 | 40,680 | 77.4% |
| Lantern activation, frame 38 | 6,880 | 14,108 | 7,896 | 44.0% |
| Stop | 1,416 | 3,992 | 1,740 | 56.4% |
| Input before wait | 3,144 | 11,148 | 4,528 | 59.4% |
| Input after wait | 2,840 | 11,404 | 4,224 | 63.0% |

Both totals include the full busy pass and the return to the scheduler in the same logical frame. Copy took 32,636 + 13,168 cycles and left 10,375 cycles free. Stack took 20,984 + 19,696 and left 15,499 free. Copy still costs 6,236 cycles more than C. Stack costs 7,340 fewer. [Measured passes and bytecode](intrinsic.json) · [Game frames](demo.json)

## Memory

| Resource in bytes | V05 | V06 |
| --- | ---: | ---: |
| Lantern Room occupied fixed ROM | 5,577 | 4,867 |
| Linked game WRAM | 1,675 | 1,675 |
| Deepest observed game stack write below initial SP | 137 | 92 |
| Game stack clearance above linked data | 6,380 | 6,425 |
| Deepest observed copy stack write below $E000 | 115 | 65 |
| Deepest observed stack workload write below $E000 | 115 | 65 |

The 128 KiB game cartridge has 11,517 bytes free in the fixed bank and seven empty banks. The stack markers measure the deepest observed CPU stack write during these runs. The VM still has a 64-word operand stack. Other scripts may use more CPU stack. [Test cartridge layout](target-layout.json) · [ROM identities](roms.json)

## Why it helped

The compact scheduler can now borrow the complete immutable bytecode from a fixed-ROM cartridge. It consumes each checked instruction prefix in place, rebases the cursor on jumps and exception skips, and calls the observer where the instruction commits. The production compiler can discard unused trace records. Stack pushes retain their individual physical writes. Probes of the linked word-commit routine counted 16 calls in copy and 32 in stack in both builds. All instrumented passes matched the uninstrumented timings and results. The call measurements in the run record include their callees, so the counts of cycles overlap. Assignment and input share variable validation and the store routine with the ordered decoder.

Moving execution into the loop alone left copy at 106,020 and stack at 114,224. A runtime choice of decoder improved both but linked both implementations. Selecting the reader by cartridge type allowed the linker to omit the unused decoder. The shared helpers live in the native dispatch bank, preserving the full interpreter’s 169 free fixed-bank bytes. [Trials and checks](run.json)

QA review found no behavioral discrepancy. Architecture review identified an unchecked range in the proposed reader API. Its final return type is a validated `FixedRom` with private fields. A constructor rejects out-of-window mappings, including in release builds. The additional bounds tests pass, and the tables above use the remeasured version. The journal also includes the [usage record](token-usage.json).

These measurements apply to games using the compact fixed-script scheduler, including Lantern Room. Cartridges with observable reads, single stepping and the extended banked interpreter retain ordered reads. Pressure Plate and Lost Raven use their own game logic. [Pocket host measurements](../RP12/PROGRESS.md) are separate.

## Reproduction

Use the [pinned build environment](../T01/BUILD.md) and a fresh Pocket fixture directory. The compact differential tests run as part of `cargo xtask verify`. They compare every opcode byte, truncated operands, error precedence, observer state, stack limits, jumps, waits and pass boundaries with the ordered interpreter.

```sh
cargo xtask verify verify-benchmark verify-generated
cargo clippy -p rgb-vm --all-targets --no-default-features --locked --offline -- -D warnings
sh tools/verify-native.sh
cargo xtask verify-target-vm verify-demo verify-viability verify-pressure-plate
export RGB_POCKET_FIXTURES="$(mktemp -d)/fixtures"
sh tools/pocket/fixtures.sh
cargo xtask verify-pocket verify-pocket-compat
```

All 17 compact VM and target tests also passed in release mode. The original timing, bytecode, store and replay controls passed. The generated suite matched 32 programs across 830 instructions and 90 core programs. Both target scripts, the banked native run and the Pressure Plate replay passed. Pocket verified the new Lantern Room image and unchanged Pressure Plate image, including the scripted suite, 14 compatibility cases, the Mac console and ten Xcode tests. Hardware, cloud and hosted CI results are pending. Keep ROMs, compiler outputs and emulator logs local. Only measurements, checksums and source belong in this change.
