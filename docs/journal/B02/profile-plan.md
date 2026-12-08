# Follow-up · Profile the lantern

Started 2026-12-08 14:25:21 UTC at `3e55a62`. B02 retained the pinned ROM hashes, the 66-frame replay and four intrinsic workloads. The question is which parts of the generated SM83 program explain the difference, especially on frames 38 and 39.

Measure the two production cartridges with emulator cycle counters at guarded machine-code boundaries. Check the reset, first and second scheduler passes, and the costs of fetching and decoding instructions. Cross-check the heaviest benchmarks with the same programs and outcomes from B02. Repeat the measurements and reconcile them with B02 before reporting the result. Keep the production game and pilot verdict intact.

Completed locally. The original cartridges matched every B02 frame and intrinsic measurement. The independent one-shot and inline-hint builds reproduced their respective results. [Findings](PROFILE.md)
