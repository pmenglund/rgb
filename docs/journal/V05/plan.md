# V05 · Reduce execution cost in the shared cartridge VM

Started 2026-12-11 17:00:32 UTC. The owner asked for separate Pocket and cartridge measurements. Keep the same clean control at `7e87ffd`, with V04 selected. This is the second part of [RP12](../../initiatives/rgb-pocket/performance/plan.md) in the same isolated checkout. Use the repository's B02 method, pinned Rust-Z80 compiler and PyBoy. No Pocket timing is an input to this experiment.

## Progress

- [x] 17:01 UTC · Identify the fixed-script production, trace, VM and benchmark builds and separate them from the extended interpreter and native Rust games.
- [x] 17:03 UTC · Reproduce V04 and inspect costs on the linked cartridge.
- [x] 17:06 UTC · Measure bounded changes to the checked decoder and keep only evidence-backed gains.
- [x] 17:13 UTC · Verify the C traces, game, benchmarks, production identities, Pocket integration and independent review.

## Method and decisions

Use the unmodified copy, stack, wait and stop bytecode plus the 66-frame Lantern Room game. Compare SM83 T-cycles, linked work RAM, measured stack depth and fixed ROM bytes separately. The 56,179-cycle budget and the original C behavior oracle stand. The hypothesis was that decoding operands across several small functions adds avoidable SM83 calls, temporary results and stack traffic. Test inlining on the compact VM and simplifying bounds checks in the fixed script reader. Avoid changing extended opcode behavior and the native bank layout. Reject any behavior mismatch, increases in observed stack use without compensating gains, and material frame regressions. Require improvements on both heavy instruction workloads and guard ROM capacity.

## Surprises and Discoveries

Compiler inlining hints alone had no timing effect. Reading the opcode before initializing the operand stream removed one helper call per instruction. The macOS CGB reference was unregistered, so the generated and native runs used the verified Linux reference pair.

## Decision Log

- 17:01 UTC · Keep V04 evidence intact. Record any new production identities separately, binding the Pocket manifest to the source revision that produced the ROM. Other games such as Pressure Plate and Lost Raven do not execute GBVM scripts.

## Outcomes and Retrospective

Completed locally. The [results](PROGRESS.md) show less CPU work on all four tests and the gameplay peak, 170 fewer fixed ROM bytes and unchanged linked WRAM. Two stress cases remain over budget. Architecture review confirmed the checked slice, ordered reads and feature configurations, and requested the final journal and usage records now included here.
