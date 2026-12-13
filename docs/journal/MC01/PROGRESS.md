# MC01 · One program for three games

2026-12-13 22:19:41 UTC · Start from a119803. Reproduce the three standalone builds and prove that a common CGB entry can launch their gameplay. Check the actual link, fixed script, transfer code, RAM separation and gameplay in PyBoy and Pocket before polishing the menu. Stop on unresolved overlap or changed standalone hashes. See the [test plan](../../initiatives/multicart/plan.md).

The original temporary Mac build lost its installation metadata. Use a private copy of the surviving T01 compiler, check its revision and LLVM gitlink against the retained Git objects, restore llvm-ar from that build and regenerate local checksums. Reinstall cargo-gb offline at the pin. Require the existing boot and three standalone hash checks.

**22:28:07 UTC.** The prototype linked into 15,538 bytes. Static RAM ended at 0xC695, below the relocated sprite buffer at 0xC800. The lowest observed stack address was 0xDF87. Both emulators reached Raven’s second room, opened the plate door and lit the lantern. All three standalone ROMs reproduced byte for byte. [Run record](run.json)
