# V04 · Bytecode fetching

The Rust interpreter reads a 16-bit operand as two separately checked bytes. This step measures reading the pair together on the linked fixed-ROM cartridge. [Plan](plan.md)

The fixed-ROM reader now fetches a big-endian operand directly from the linked script slice. Other cartridge implementations use two ordered reads. Every failure reports the address of the first missing byte. Opcode and single-byte reads still take their original path. [Interpreter measurements](intrinsic.json)

| SM83 T-cycles | C | After startup fix | After operand fetch |
|---|---:|---:|---:|
| Lantern activation, physical frame 38 | 6,880 | 19,356 | 15,804 |
| Stop | 1,416 | 4,452 | 4,452 |
| Copy eight words | 39,568 | 215,368 | 172,936 |
| Input before and after waiting | 3,144 / 2,840 | 14,372 / 14,524 | 12,604 / 12,756 |
| Push and pop 32 words | 48,020 | 262,692 | 206,116 |

Copy and stack cost fell by 19.7% and 21.5% respectively. Both exceed the approved 56,179 T-cycle budget. Every gameplay frame passed, with a worst-case measurement upper bound of 15,868. All 66 frames matched the original C game on both Rust builds. [Frame and memory measurements](demo.json) · [Gate results](report.json)

The game used 151 more fixed-ROM bytes than V03, leaving 10,637 bytes free and seven empty banks. Linked WRAM stayed at 1,675 bytes. The deepest observed stack write left 6,378 bytes of clearance, up from 6,362.

Reproduce the results at this revision using the [pinned toolchain and PyBoy 2.9.0](../T01/BUILD.md). Use the host compiler for `make verify verify-generated` and the target compiler for `make verify-benchmark verify-target-vm verify-demo verify-viability`. The compatibility oracle is MIT-licensed GBVM `bd6f41cc5e05cbe6601dcc7f8e2db89bed527fe3`, `src/core/vm.c`, `VM_STEP`, lines 548–625. The Rust range checks and cartridge method are original. [Baseline](../V03/PROGRESS.md) · [ROM identities](roms.json)

Architecture review prompted an explicit byte-order name for the cartridge read. We also built the suggested raw byte-pair return. Copy took 175,528 cycles and stack took 209,572, so the committed interface returns the explicitly decoded scalar. The renamed implementation reproduced the original scalar ROMs byte for byte. QA confirmed error behavior, bank crossing and the original replay checks. We removed a machine-address claim that the published benchmark JSON did not substantiate.

Local verification closed at 2026-12-08T15:50:19Z. Elapsed time was 337 seconds. Active time was unavailable. Cloud and physical Chromatic verification are pending. [Usage record](token-usage.json)
