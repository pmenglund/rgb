# Pilot compatibility

Lantern Room matched C on all 66 replay frames. The current Rust implementation failed the approved CPU budget. Cloud, hosted CI and physical devices remain pending. [Game replay](../P01/comparison.json) · [Budget results](../B02/PROGRESS.md)

| Passing observations | C reference | Rust implemented | Host parity | Target emulator | Chromatic | Original hardware |
|---|---:|---:|---:|---:|---:|---:|
| Opcode | 9/134 | 9/134 | 9/134 | 8/134 | 0/134 | 0/134 |
| Subsystem | 0/9 | 0/9 | 0/9 | 0/9 | 0/9 | 0/9 |

Each pass covers the recorded single-context fixtures. Subsystem rows describe broader upstream behaviors. Where a fixture exercises part of one, the JSON records its scope and the related evidence. [Machine-readable matrix and evidence digests](dashboard.json)

| Feature | C | Implemented | Host | Emulator | Chromatic | Original |
|---|---|---|---|---|---|---|
| GBVM-00 · OP_VM_STOP | [pass](../../../docs/journal/R01/stack-and-wait-trace.json) | [pass](../../../crates/rgb-vm/tests/core.rs) | [pass](../../../docs/journal/Q01/seeded-results.json) | [pass](../../../docs/journal/V02/target-traces.json) | pending | pending |
| GBVM-01 · OP_VM_PUSH_CONST | [pass](../../../docs/journal/R01/stack-and-wait-trace.json) | [pass](../../../crates/rgb-vm/tests/core.rs) | [pass](../../../docs/journal/Q01/seeded-results.json) | [pass](../../../docs/journal/V02/target-traces.json) | pending | pending |
| GBVM-02 · OP_VM_POP | [pass](../../../docs/journal/R01/stack-and-wait-trace.json) | [pass](../../../crates/rgb-vm/tests/core.rs) | [pass](../../../docs/journal/Q01/seeded-results.json) | [pass](../../../docs/journal/V02/target-traces.json) | pending | pending |
| GBVM-04 · OP_VM_CALL | pending | pending | pending | pending | pending | pending |
| GBVM-05 · OP_VM_RET | pending | pending | pending | pending | pending | pending |
| GBVM-06 · OP_VM_GET_FAR | pending | pending | pending | pending | pending | pending |
| GBVM-07 · OP_VM_LOOP | pending | pending | pending | pending | pending | pending |
| GBVM-08 · OP_VM_SWITCH | pending | pending | pending | pending | pending | pending |
| GBVM-09 · OP_VM_JUMP | [pass](../../../docs/journal/Q01/seeded-results.json) | [pass](../../../crates/rgb-vm/tests/core.rs) | [pass](../../../docs/journal/Q01/seeded-results.json) | pending | pending | pending |
| GBVM-0A · OP_VM_CALL_FAR | pending | pending | pending | pending | pending | pending |
| GBVM-0B · OP_VM_RET_FAR | pending | pending | pending | pending | pending | pending |
| GBVM-0D · OP_VM_INVOKE | pending | pending | pending | pending | pending | pending |
| GBVM-0E · OP_VM_BEGINTHREAD | pending | pending | pending | pending | pending | pending |
| GBVM-0F · OP_VM_IF | pending | pending | pending | pending | pending | pending |
| GBVM-10 · OP_VM_PUSH_VALUE_IND | pending | pending | pending | pending | pending | pending |
| GBVM-11 · OP_VM_PUSH_VALUE | pending | pending | pending | pending | pending | pending |
| GBVM-12 · OP_VM_RESERVE | pending | pending | pending | pending | pending | pending |
| GBVM-13 · OP_VM_SET | [pass](../../../docs/journal/R01/stack-and-wait-trace.json) | [pass](../../../crates/rgb-vm/tests/core.rs) | [pass](../../../docs/journal/Q01/seeded-results.json) | [pass](../../../docs/journal/V02/target-traces.json) | pending | pending |
| GBVM-14 · OP_VM_SET_CONST | [pass](../../../docs/journal/Q01/seeded-results.json) | [pass](../../../crates/rgb-vm/tests/core.rs) | [pass](../../../docs/journal/Q01/seeded-results.json) | [pass](../../../docs/journal/P01/comparison.json) | pending | pending |
| GBVM-15 · OP_VM_RPN | pending | pending | pending | pending | pending | pending |
| GBVM-16 · OP_VM_JOIN | pending | pending | pending | pending | pending | pending |
| GBVM-17 · OP_VM_TERMINATE | pending | pending | pending | pending | pending | pending |
| GBVM-18 · OP_VM_IDLE | [pass](../../../docs/journal/R01/input-and-exception-trace.json) | [pass](../../../crates/rgb-vm/tests/core.rs) | [pass](../../../docs/journal/Q01/seeded-results.json) | [pass](../../../docs/journal/V02/target-traces.json) | pending | pending |
| GBVM-19 · OP_VM_GET_TLOCAL | pending | pending | pending | pending | pending | pending |
| GBVM-1A · OP_VM_IF_CONST | pending | pending | pending | pending | pending | pending |
| GBVM-1B · OP_VM_ASM | pending | pending | pending | pending | pending | pending |
| GBVM-1C · OP_VM_RATE_LIMIT_CONST | pending | pending | pending | pending | pending | pending |
| GBVM-23 · OP_VM_INIT_RNG | pending | pending | pending | pending | pending | pending |
| GBVM-24 · OP_VM_RAND | pending | pending | pending | pending | pending | pending |
| GBVM-25 · OP_VM_LOCK | pending | pending | pending | pending | pending | pending |
| GBVM-26 · OP_VM_UNLOCK | pending | pending | pending | pending | pending | pending |
| GBVM-27 · OP_VM_RAISE | [pass](../../../docs/journal/R01/input-and-exception-trace.json) | [pass](../../../crates/rgb-vm/tests/core.rs) | [pass](../../../docs/journal/Q01/seeded-results.json) | [pass](../../../docs/journal/V02/target-traces.json) | pending | pending |
| GBVM-28 · OP_VM_SET_INDIRECT | pending | pending | pending | pending | pending | pending |
| GBVM-29 · OP_VM_GET_INDIRECT | pending | pending | pending | pending | pending | pending |
| GBVM-2A · OP_VM_TEST_TERMINATE | pending | pending | pending | pending | pending | pending |
| GBVM-2B · OP_VM_POLL_LOADED | pending | pending | pending | pending | pending | pending |
| GBVM-2C · OP_VM_PUSH_REFERENCE | pending | pending | pending | pending | pending | pending |
| GBVM-2D · OP_VM_CALL_NATIVE | pending | pending | pending | pending | pending | pending |
| GBVM-2E · OP_VM_SAVE_PEEK | pending | pending | pending | pending | pending | pending |
| GBVM-2F · OP_VM_SAVE_CLEAR | pending | pending | pending | pending | pending | pending |
| GBVM-30 · OP_VM_ACTOR_MOVE_TO | pending | pending | pending | pending | pending | pending |
| GBVM-31 · OP_VM_ACTOR_ACTIVATE | pending | pending | pending | pending | pending | pending |
| GBVM-32 · OP_VM_ACTOR_SET_DIR | pending | pending | pending | pending | pending | pending |
| GBVM-33 · OP_VM_ACTOR_DEACTIVATE | pending | pending | pending | pending | pending | pending |
| GBVM-34 · OP_VM_ACTOR_SET_ANIM | pending | pending | pending | pending | pending | pending |
| GBVM-35 · OP_VM_ACTOR_SET_POS | pending | pending | pending | pending | pending | pending |
| GBVM-36 · OP_VM_ACTOR_EMOTE | pending | pending | pending | pending | pending | pending |
| GBVM-37 · OP_VM_ACTOR_SET_BOUNDS | pending | pending | pending | pending | pending | pending |
| GBVM-38 · OP_VM_ACTOR_SET_SPRITESHEET | pending | pending | pending | pending | pending | pending |
| GBVM-39 · OP_VM_ACTOR_REPLACE_TILE | pending | pending | pending | pending | pending | pending |
| GBVM-3A · OP_VM_ACTOR_GET_POS | pending | pending | pending | pending | pending | pending |
| GBVM-3C · OP_VM_ACTOR_GET_DIR | pending | pending | pending | pending | pending | pending |
| GBVM-3D · OP_VM_ACTOR_SET_ANIM_TICK | pending | pending | pending | pending | pending | pending |
| GBVM-3E · OP_VM_ACTOR_SET_MOVE_SPEED | pending | pending | pending | pending | pending | pending |
| GBVM-3F · OP_VM_ACTOR_SET_FLAGS | pending | pending | pending | pending | pending | pending |
| GBVM-40 · OP_VM_LOAD_TEXT | pending | pending | pending | pending | pending | pending |
| GBVM-41 · OP_VM_DISPLAY_TEXT | pending | pending | pending | pending | pending | pending |
| GBVM-42 · OP_VM_OVERLAY_SETPOS | pending | pending | pending | pending | pending | pending |
| GBVM-43 · OP_VM_LOAD_TEXT_EX | pending | pending | pending | pending | pending | pending |
| GBVM-44 · OP_VM_OVERLAY_WAIT | pending | pending | pending | pending | pending | pending |
| GBVM-45 · OP_VM_OVERLAY_MOVE_TO | pending | pending | pending | pending | pending | pending |
| GBVM-46 · OP_VM_OVERLAY_SHOW | pending | pending | pending | pending | pending | pending |
| GBVM-47 · OP_VM_OVERLAY_CLEAR | pending | pending | pending | pending | pending | pending |
| GBVM-48 · OP_VM_CHOICE | pending | pending | pending | pending | pending | pending |
| GBVM-4B · OP_VM_SET_FONT | pending | pending | pending | pending | pending | pending |
| GBVM-4C · OP_VM_OVERLAY_SET_SUBMAP_EX | pending | pending | pending | pending | pending | pending |
| GBVM-4D · OP_VM_OVERLAY_SCROLL | pending | pending | pending | pending | pending | pending |
| GBVM-4E · OP_VM_OVERLAY_SET_SCROLL | pending | pending | pending | pending | pending | pending |
| GBVM-4F · OP_VM_OVERLAY_SET_SUBMAP | pending | pending | pending | pending | pending | pending |
| GBVM-50 · OP_VM_LOAD_TILESET | pending | pending | pending | pending | pending | pending |
| GBVM-51 · OP_VM_SET_SPRITE_VISIBLE | pending | pending | pending | pending | pending | pending |
| GBVM-52 · OP_VM_INPUT_WAIT | pending | pending | pending | pending | pending | pending |
| GBVM-53 · OP_VM_INPUT_ATTACH | pending | pending | pending | pending | pending | pending |
| GBVM-54 · OP_VM_INPUT_GET | [pass](../../../docs/journal/R01/input-and-exception-trace.json) | [pass](../../../crates/rgb-vm/tests/core.rs) | [pass](../../../docs/journal/Q01/seeded-results.json) | [pass](../../../docs/journal/V02/target-traces.json) | pending | pending |
| GBVM-55 · OP_VM_CONTEXT_PREPARE | pending | pending | pending | pending | pending | pending |
| GBVM-56 · OP_VM_OVERLAY_SET_MAP | pending | pending | pending | pending | pending | pending |
| GBVM-57 · OP_VM_FADE | pending | pending | pending | pending | pending | pending |
| GBVM-58 · OP_VM_TIMER_PREPARE | pending | pending | pending | pending | pending | pending |
| GBVM-59 · OP_VM_TIMER_SET | pending | pending | pending | pending | pending | pending |
| GBVM-5A · OP_VM_GET_TILE_XY | pending | pending | pending | pending | pending | pending |
| GBVM-5B · OP_VM_REPLACE_TILE | pending | pending | pending | pending | pending | pending |
| GBVM-5C · OP_VM_POLL | pending | pending | pending | pending | pending | pending |
| GBVM-5D · OP_VM_SET_SPRITE_MODE | pending | pending | pending | pending | pending | pending |
| GBVM-5E · OP_VM_REPLACE_TILE_XY | pending | pending | pending | pending | pending | pending |
| GBVM-5F · OP_VM_INPUT_DETACH | pending | pending | pending | pending | pending | pending |
| GBVM-60 · OP_VM_MUSIC_PLAY | pending | pending | pending | pending | pending | pending |
| GBVM-61 · OP_VM_MUSIC_STOP | pending | pending | pending | pending | pending | pending |
| GBVM-62 · OP_VM_MUSIC_MUTE | pending | pending | pending | pending | pending | pending |
| GBVM-63 · OP_VM_SOUND_MASTERVOL | pending | pending | pending | pending | pending | pending |
| GBVM-65 · OP_VM_MUSIC_ROUTINE | pending | pending | pending | pending | pending | pending |
| GBVM-66 · OP_VM_SFX_PLAY | pending | pending | pending | pending | pending | pending |
| GBVM-67 · OP_VM_MUSIC_SETPOS | pending | pending | pending | pending | pending | pending |
| GBVM-68 · OP_VM_SCENE_PUSH | pending | pending | pending | pending | pending | pending |
| GBVM-69 · OP_VM_SCENE_POP | pending | pending | pending | pending | pending | pending |
| GBVM-6A · OP_VM_SCENE_POP_ALL | pending | pending | pending | pending | pending | pending |
| GBVM-6B · OP_VM_SCENE_STACK_RESET | pending | pending | pending | pending | pending | pending |
| GBVM-6C · OP_VM_SIO_SET_MODE | pending | pending | pending | pending | pending | pending |
| GBVM-6D · OP_VM_SIO_EXCHANGE | pending | pending | pending | pending | pending | pending |
| GBVM-70 · OP_VM_CAMERA_MOVE_TO | pending | pending | pending | pending | pending | pending |
| GBVM-71 · OP_VM_CAMERA_SET_POS | pending | pending | pending | pending | pending | pending |
| GBVM-72 · OP_VM_TIMER_STOP | pending | pending | pending | pending | pending | pending |
| GBVM-73 · OP_VM_TIMER_RESET | pending | pending | pending | pending | pending | pending |
| GBVM-74 · OP_VM_ACTOR_TERMINATE_UPDATE | pending | pending | pending | pending | pending | pending |
| GBVM-75 · OP_VM_ACTOR_SET_ANIM_FRAME | pending | pending | pending | pending | pending | pending |
| GBVM-76 · OP_VM_MEMSET | pending | pending | pending | pending | pending | pending |
| GBVM-77 · OP_VM_MEMCPY | pending | pending | pending | pending | pending | pending |
| GBVM-78 · OP_VM_RTC_LATCH | pending | pending | pending | pending | pending | pending |
| GBVM-79 · OP_VM_RTC_GET | pending | pending | pending | pending | pending | pending |
| GBVM-7A · OP_VM_RTC_SET | pending | pending | pending | pending | pending | pending |
| GBVM-7B · OP_VM_RTC_START | pending | pending | pending | pending | pending | pending |
| GBVM-7C · OP_VM_LOAD_PALETTE | pending | pending | pending | pending | pending | pending |
| GBVM-7E · OP_VM_SGB_TRANSFER | pending | pending | pending | pending | pending | pending |
| GBVM-7F · OP_VM_RUMBLE | pending | pending | pending | pending | pending | pending |
| GBVM-80 · OP_VM_PROJECTILE_LAUNCH | pending | pending | pending | pending | pending | pending |
| GBVM-81 · OP_VM_PROJECTILE_LOAD_TYPE | pending | pending | pending | pending | pending | pending |
| GBVM-83 · OP_VM_ACTOR_GET_ANIM_FRAME | pending | pending | pending | pending | pending | pending |
| GBVM-84 · OP_VM_ACTOR_SET_ANIM_SET | pending | pending | pending | pending | pending | pending |
| GBVM-85 · OP_VM_SWITCH_TEXT_LAYER | pending | pending | pending | pending | pending | pending |
| GBVM-86 · OP_VM_ACTOR_GET_ANGLE | pending | pending | pending | pending | pending | pending |
| GBVM-87 · OP_VM_ACTOR_SET_SPRITESHEET_BY_REF | pending | pending | pending | pending | pending | pending |
| GBVM-88 · OP_VM_ACTOR_MOVE_CANCEL | pending | pending | pending | pending | pending | pending |
| GBVM-89 · OP_VM_SIN_SCALE | pending | pending | pending | pending | pending | pending |
| GBVM-8A · OP_VM_COS_SCALE | pending | pending | pending | pending | pending | pending |
| GBVM-8B · OP_VM_SET_TEXT_SOUND | pending | pending | pending | pending | pending | pending |
| GBVM-8C · OP_VM_PRINTER_DETECT | pending | pending | pending | pending | pending | pending |
| GBVM-8D · OP_VM_PRINT_OVERLAY | pending | pending | pending | pending | pending | pending |
| GBVM-8E · OP_VM_ACTOR_BEGIN_UPDATE | pending | pending | pending | pending | pending | pending |
| GBVM-8F · OP_VM_ACTOR_MOVE_TO_INIT | pending | pending | pending | pending | pending | pending |
| GBVM-90 · OP_VM_ACTOR_MOVE_TO_X | pending | pending | pending | pending | pending | pending |
| GBVM-91 · OP_VM_ACTOR_MOVE_TO_Y | pending | pending | pending | pending | pending | pending |
| GBVM-92 · OP_VM_ACTOR_MOVE_TO_XY | pending | pending | pending | pending | pending | pending |
| GBVM-93 · OP_VM_ACTOR_MOVE_TO_SET_DIR_X | pending | pending | pending | pending | pending | pending |
| GBVM-94 · OP_VM_ACTOR_MOVE_TO_SET_DIR_Y | pending | pending | pending | pending | pending | pending |
| GBVM-95 · OP_VM_ACTOR_SET_ANIM_MOVING | pending | pending | pending | pending | pending | pending |
| runtime.scheduler · Context scheduling, waits, exceptions and quant expiry | pending | pending | pending | pending | pending | pending |
| runtime.contexts · Context allocation, arguments and thread lifetime | pending | pending | pending | pending | pending | pending |
| runtime.memory · Shared globals and fixed context stack storage | pending | pending | pending | pending | pending | pending |
| runtime.banking · Instruction fetch and ROM bank selection | pending | pending | pending | pending | pending | pending |
| runtime.frames · Logical frames, game update order and input sampling | pending | pending | pending | pending | pending | pending |
| runtime.interrupts · VBlank interrupt processing | pending | pending | pending | pending | pending | pending |
| runtime.input · Controller sampling and state transitions | pending | pending | pending | pending | pending | pending |
| runtime.graphics · Actor rendering and sprite output | pending | pending | pending | pending | pending | pending |
| runtime.random · Seeded random values used by scripts | pending | pending | pending | pending | pending | pending |
