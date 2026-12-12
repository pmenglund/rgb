# V09 · Shared frame processing

[Lantern Room](frames.json) used **7.3% fewer active cycles** across its 66-frame replay. Pressure Plate used **6.8% fewer** over 152 frames. Both reached the room three frames earlier in PyBoy. This measures emulated work available to games, with the visual refresh rate unchanged.

| Active SM83 T-cycles or bytes | Lantern V08 | Lantern V09 | Plate V08 | Plate V09 |
| --- | ---: | ---: | ---: | ---: |
| Replay | 304,012 | 281,872 | 366,148 | 341,128 |
| Peak frame | 6,596 | 6,484 | 5,052 | 4,532 |
| Video loop | 53,340 | 29,088 | 59,320 | 29,444 |
| Joypad | 13,200 | 13,200 | 30,400 | 30,400 |
| Occupied fixed ROM | 4,713 | 4,585 | 2,740 | 2,612 |
| WRAM | 1,675 | 1,675 | 6 | 6 |
| Deepest observed stack write | 90 | 90 | 48 | 44 |

The [control](control.json) reproduced both old ROM digests. Video time runs from leaving the LCD poll to entering the input reader, including the call instruction. Both programs already use checked video addresses. The display adapter can exclude the remaining color registers with one comparison and advance through a slice without computing an end pointer. The 32-write [port test](video.json) fits nine stores in each full window, up from five. All stores retained their order, payload and legal LCD access. The 52 Lantern and 33 Plate gameplay writes retained their frame numbers too.

The same game logic still costs 83,108 cycles in Pressure Plate movement and collision and 8,480 in Lantern tile lookups. Lantern inlines other movement work. The compact script itself used 4,880 cycles inside fixed_pass. The [C game](demo.json) used 159,244 active cycles in total. The frame probe excludes LCD polling and leaves interrupt work active. Timing may shift by 64 cycles at a frame edge. Stack markers only cover these inputs.

The starter inspection test caught the first game state paired with a blank picture at PyBoy frame 89. A second run happened to pass because the live reader samples intermittently. The PyBoy starter now waits one full scanout to publish its first record. An independent test checks every startup tick. The production and named Pocket builds keep their original publication behavior.

Run `cargo xtask verify-frame-benchmark verify-pressure-plate verify-starter verify-demo verify-viability verify-target-vm verify-compact-benchmark` with the pinned [compiler](../T01/BUILD.md) and PyBoy. The [plan](plan.md) and [run](run.json) give the controls and verification scope. No ROMs are published.

QA requested scanline checks, an exact inspection startup test and the complete execution record. The final reruns verified all three. A deliberately corrupted video value failed the sequence check. Both rebuilt Pocket fixtures passed the scripted suite, compatibility tests, Mac console and Xcode checks. Hosted CI and hardware remain unverified.
