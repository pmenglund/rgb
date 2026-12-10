# B02 · Performance and room for content

The comparison uses the same game and controller inputs as P01. It also exercises the four scripts measured in B01 so an inexpensive demo interaction cannot hide an expensive VM operation. [Plan](plan.md)

## Timing and memory

The Rust build failed the approved CPU budget. The heaviest production frame was frame 38, when the lantern entered its first scripted state. Rust used 59,512 active T-cycles, above the limit of 56,179. C used 6,880 that frame. The Rust game still finished the update within the display frame and matched C on all 66 replay frames. One of the 66 Rust frames missed the required headroom.

| Workload | C cycles in the heaviest logical frame | Rust cycles | Rust result |
|---|---:|---:|---|
| Stop | 1,416 | 4,452 | Pass |
| Copy eight words | 39,568 | 215,368 | Fail |
| Read input across a wait | 3,144 | 14,524 | Pass |
| Push and pop 32 words | 48,020 | 262,692 | Fail |

Rust left seven full cartridge banks, 10,745 bytes in fixed ROM, and 6,517 bytes between static data and the initial stack. The deepest observed stack write in the replay left 6,362 bytes. All four memory limits passed. The local emulator results give a performance no-go for this implementation. Physical hardware remains unavailable.

[Gate results](report.json) · [Every measured frame](demo.json) · [Intrinsic calls](intrinsic.json) · [Measurement method](METHOD.md)

QA found that the assessor recognized a fresh single-host report but missed the C builds in the saved two-host evidence. The verifier now recalculates every gate from the publication files and compares the complete verdict. Architecture review confirmed the timing boundaries and the observed memory margins. [Run record](viability-run.json)

A clean clone of `fd5b077` reproduced the observed no-go. [Measured tokens](token-usage.json)

On December 8, a follow-up profile separated script launch from interpreter work. The Rust launch cleared 1,665 bytes. A one-shot test build removed that clear and brought the heaviest frame under budget. Repeated bytecode fetches accounted for 53% of the copy and stack benchmarks. [Profile and experiments](PROFILE.md)

## 2026-12-08 UTC · Script launch

On Linux x86-64, the pinned compiler reproduced the Rust pilot cartridge byte for byte. Starting the lantern script now preserves globals and sets the stack depth to zero. The full VM reset remains available for workloads that need fresh storage.

| Lantern Room, frame 38 | C | Rust pilot | Rust with the new launch |
|---|---:|---:|---:|
| Active SM83 T-cycles | 6,880 | 59,512 | 19,356 |
| Conservative upper bound | 6,944 | 59,576 | 19,420 |

The change saved 40,156 active T-cycles (67.5%). The upper bound passed the 56,179-cycle budget on all 66 replay frames. Pixels, tile maps, input response and VBlank cadence matched the C game. The interpreter benchmarks start timing after launch. Copying eight words and pushing and popping 32 words still exceed the budget. [Build identities and measured frames](script-launch.json)

A separate ROM reader experiment used wrapping subtraction and the slice bound to reject out-of-range addresses. Copy took 216,664 cycles and stack took 264,276, both slower than the existing reader. The script launch experiment kept the existing reader. The later [V04 operand fetch optimization](../V04/PROGRESS.md) reduced the busiest frame to 15,804 active T-cycles.

## 2026-12-10 UTC · Reconcile PR #2 with the extended VM

The extended VM already preserves globals on launch and completes outstanding script handles. The regression test now also checks the last global slot. The [full-reset comparison](METHOD.md) uses the original source snapshot so later changes to bytecode fetching cannot alter the control.

On Apple Silicon, both builds passed the 66-frame replay and the fault controls. The pilot and V04 reports matched their published files byte for byte. Copy and stack still missed their budgets. The generated tests matched 32 programs and 90 core cases using the pinned Linux reference ROMs. The locally built color ROM has no macOS entry in the [reference manifest](../../../reference/oracle/builds.json).
