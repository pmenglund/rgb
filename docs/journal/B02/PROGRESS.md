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
