# GBVM instruction parity

Work began at 18:47:26 UTC on 2026-12-08 from `33f71157d9109ea63645d009ee110355e17cf103`. The denominator is the 134 defined opcodes in the GB Studio 4.3.3 inventory. This branch extends the nine-opcode pilot; the three published pilot cartridges still select the original feature set.

## Current coverage

Every one of the **134 defined instructions** has a Rust handler and a passing comparison with the pinned C implementation on an emulated Game Boy. The host covers **131**. The three target-only handlers execute original SM83 code supplied by the cartridge for `VM_ASM`, `VM_INVOKE` and `VM_CALL_NATIVE`. Both verification scripts enforce the counts from observed instruction traces. [Coverage by instruction](coverage.json) · [Host comparisons](core.json) · [Emulator comparisons](native.json)

## Initial coverage

The extended Rust VM adds 26 portable opcodes covering calls, returns, branches, stack references, indirect variables, rate limiting, random numbers, locks, polling the load flag, bulk word operations, and scaled sine and cosine. The host and the SM83 cartridge each run the fixture programs against the pinned C oracle. The clock test supplies identical VBlank counts. The random generator uses a 16-bit linear recurrence inferred from seeded C runs at 0, 1, 2, 3, 255, 256, 65535 and 21930. The fixtures also exercise range reduction, overflow and reseeding.

Three additional opcodes run original cartridge machine code on SM83. The inline program returns through `VM_ENDASM`. The native call reads the selected bank through GBDK's shadow and writes through the context's stack pointer. The invoke fixture links the pinned SDCC bytes of `wait_frames` at their original bank and address in the Rust test image. PyBoy breaks at the three routine entry points. The test checks instruction order, stack, committed globals, bank, resume PC, scheduler results and argument cleanup. A changed inline immediate must cause an observable state mismatch.

This first checkpoint brought the implementation to **38/134**. The Rust host has C parity fixtures for 35 opcodes. The Rust target has C parity fixtures for 38, including the previously host-only absolute jump. Validation applies to the recorded cases. The pilot's physical-store checks remain enabled for its original instructions. The new comparisons inspect committed memory and execution boundaries. The timing observations are logical scheduler passes. Hardware cycles and physical devices have separate evidence requirements.

The initial extension ran a single script context. Existing cartridges may contain references to additional engine symbols and memory layouts. Linking the original native routine requires those references to resolve in the target image. The 96 opcodes outstanding at that checkpoint included the RPN evaluator, concurrent threads and instructions that depend on engine state such as actors, scenes, UI, sound, storage and peripherals.

[Portable cases](../../../compatibility/programs/core.json) · [Host results](core.json) · [Target results](native.json) · [Pinned opcode and handler inventory](../../../compatibility/opcodes.jsonl)

## Reproduction

Run these commands from the repository root in the pinned build environment. Use host Cargo for the first four commands. For the last command put the pinned SM83 compiler and cargo-gb on PATH. The verification scripts accept the documented `RGB_ORACLE_DIR`, `RGB_EMULATOR_PYTHON`, `RGB_LLVM_BIN` and `RGB_EVIDENCE_DIR` overrides.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo test --workspace --locked --offline
sh tools/verify-generated.sh
sh tools/verify-native.sh
```

The Foundation workflow runs the host replay against a fresh C build. The native check uses the pinned Rust-Z80 toolchain. The runtime and fixtures build offline once the verified inputs are present. The generated cartridge containing GBDK code stays in a temporary directory. The committed reports contain observations and digests.

## Source and troubleshooting

Source-derived behavior uses the MIT-licensed GBVM commit `bd6f41cc5e05cbe6601dcc7f8e2db89bed527fe3`. The instruction inventory identifies the source symbol and declaration line for each bytecode. The context layout and native update convention come from `include/vm.h` (`SCRIPT_CTX`, `FAR_CALL_EX`, `SCRIPT_UPDATE_FN`), the inline return sequence from `include/vm.i` (`VM_ENDASM`), and native dispatch from `src/core/vm.c` (`vm_asm`, `vm_call_native`, `vm_invoke`, `VM_STEP`). The native ABI shim is assembled by LLVM and linked directly into the Rust cartridge. The GBDK binary routine is obtained at test time from a digest-verified C ROM.

During bring-up the target linker required LLVM's leading underscore on exported assembly labels. The linker folded two identical trace hooks into one address; distinct status values now keep both observations available. A PyBoy breakpoint changes the opcode byte visible to a data read, so the banked data fixture reads the adjacent unhooked bytes. The owner selected original target execution for native calls. Active time and token usage were unavailable.

[GBVM MIT notice](../../../LICENSES/GBVM-MIT.txt) · [Build pins](../../../reference/rust-target.json)

The published Lantern Room ROM rebuilt to SHA-256 `691e7eac2418ada7cf7f3b43dea9303d235d741a8e51311ac46d47ba3919ac82`. The legacy T01 verification wrapper requires a reviewed Linux boot-ROM digest, which is absent on this baseline. The dedicated V03 emulator check builds and tests the target independently.

The direct V02 Linux build reproduced both archived layout and trace reports byte for byte. It also reproduced the recorded target cartridge SHA-256 `c2ddacc675430c61b8c0458507ff9af8f2ed407a35355b2319679eb2f541c26a`. A fresh checkout reproduced the V03 target report before the final coverage fields were added.

The implementation checkpoint reached 36 verified opcodes at 19:08:39 UTC, 21 minutes and 13 seconds after work began. [Per-platform opcode IDs and remaining inventory](coverage.json)

Scaled sine and cosine use the pinned MIT-licensed `src/core/vm_math.c` handlers `vm_sin_scale` and `vm_cos_scale` and the quarter-turn symmetry in `include/sincos.h` (`sine_wave`, `SIN`, `COS`). Both Rust platforms matched C on signed inputs, wrapped products, quadrant boundaries and accuracy settings 0, 3 and 7. These programs exposed a missing observation in the target comparator when a quantum ended immediately after a global write. It now compares committed globals at every scheduler boundary. Reproduce the per-opcode report with `python3 tools/gbvm-coverage.py`.

## Rust engine services

The owner selected a full Rust engine port. Cartridge-supplied SM83 code retains its native ABI. C is the independent oracle. On top of the 38-opcode checkpoint, the Rust host and target executed 34 further instructions. The comparisons now also inspect actor records, event slots, UI text bytes and peripheral registers. The actor table has 21 entries. The input and timer services retain the pinned slot masking and rebind semantics. Text comparisons cover signed and fixed-width values, control bytes, banked strings and right-to-left numbers. Audio register checks enable PyBoy APU emulation and mute playback. The target keeps mapper switching and native trampolines in fixed ROM so ordinary Rust code can also occupy bank one.

These handlers derive from the MIT-covered pinned sources `src/core/vm_actor.c`, `src/core/actor.c` (frames, direction and animation), `src/core/vm_gameboy.c` (input and timer configuration, sprite controls), `src/core/vm_music.c` (event registration and master volume), `src/core/vm_ui.c`, `src/core/gb/vm_ui_a.s` (number formatting behavior), `include/events.h`, `include/ui.h` and `include/gbs_types.h`. The inventory links each opcode to its handler. The comparison ROMs are built independently.


The Rust scheduler now implements the 16 contexts, active and free lists, per-context stacks, handle notification, join, terminate and lock arbitration from pinned MIT `src/core/vm.c` (`vm_beginthread`, `vm_join`, `vm_terminate`, `script_execute`, `script_terminate`, `script_runner_update`). The trace captures each selected context at dispatch and observes handle writes during scheduler cleanup. Programs cover stack references across contexts, waiting while locked, cancellation and ID reuse.

RTC and rumble use the mapper register operations specified by pinned MIT `src/core/vm_rtc.c`, `include/rtc.h`, `include/system.h` and `src/core/vm_gameboy.c:vm_rumble`. The RTC fixture fits an MBC3 to each emulator test cartridge by changing the header. Each executes its own implementation against PyBoy’s RTC. The comparison observes bank selection and values from latched seconds, minutes, hours and nine-bit days. Rumble evidence covers the bank-select flag. Physical motor output is untested.


The RPN implementation covers all 27 operators and all nine operand forms from pinned MIT `src/core/vm.c:vm_rpn`. `src/core/math_atan2.c:atan2_table` supplies the quantized direction table. Tests cover signed overflow, zero divisors, fixed entry-SP references and reading and writing the Game Boy scroll registers. CPU memory access on target includes mapped game-owned WRAM, video RAM, cartridge RAM and supported I/O. The port of `vm_poll` and the event queue follows `src/core/vm_gameboy.c` and `src/core/music_manager.c:music_events_poll`. The debugging instruction implements the optional VBlank wait and SM83 marker from `src/core/vm.c:vm_test_terminate`.

Save peek and clear implement the MIT handlers in `src/core/vm_load_save.c` and slot and block rules in `src/core/load_save.c`. The fixture derives the state size from the oracle's 23 save blocks, seeds SRAM through the script, and verifies successful reads, signature invalidation, and slot isolation. The linked game provides its signature and state size to the Rust VM.

The native build now uses a 128 KiB ROM with a fixed trampoline, dispatch in bank 1 and engine code in bank 4. Banks 2 and 3 are available to the cartridge-native fixtures. Linker assertions enforce capacity. In-place WRAM initialization avoids a 5 KiB ROM initializer and a temporary larger than the available SM83 stack.


Scene stack push, pop, pop-all and reset follow pinned MIT `src/core/vm_scene.c`. Popping restores player coordinates and direction and raises the original change-scene exception. Both targets compare the three payload bytes and parameter bank with C. Movement, activation, cancellation and update scripts follow `src/core/vm_actor.c`, `src/core/actor.c`, `src/core/collision.c` and `include/linked_list.h`. The fixtures inspect actor state, active/inactive list links, thread handles and scheduler waits. Collision cases include actual nonzero map tiles and a collidable player. The Rust cartridge executes movement in bank 5. Separate engine input, timer and music update entry points dispatch cooperative scripts with the handle lifecycle specified by `src/core/events.c` and `src/core/music_manager.c`.

## Tiles, sprites and overlays

The 63 portable programs now include sprite sheets, animation lookup tables, emotes, background assets, tile replacement, overlay scrolling and framed windows. They compare the full VRAM contents after scheduler passes on monochrome Game Boy and Game Boy Color. The CGB comparison uses a second reference built with GBVM's CGB configuration. Its Linux ROM SHA-256 is recorded in the host and target reports. A CGB header on the monochrome reference omits the conditional attribute writes and cannot validate this path.

The port follows the pinned MIT source in `src/core/vm_actor.c`, `vm_ui.c`, `vm_scene.c`, `ui.c`, `vm_gameboy.c`, and `data_manager.c`. See the handler symbols in the instruction inventory. Rust implements the VRAM access and tile transfer loops.

## Printer, palettes and Super Game Boy packets

The printer fixtures compare the complete outgoing serial stream for detection and a two-row overlay on an open cable, along with the returned status words. The target port transmits packets over SB/SC and restores the serial interrupt enable bit. Monochrome and color fixtures compare palette buffers, hardware palette contents, fade state, and modal completion for black and white fades. The Super Game Boy fixtures decode the physical P14/P15 writes into command packets on both cartridge builds. These tests run in PyBoy. Physical printer output, LCD color and SNES reception remain unmeasured.

The printer and palette logic follows `src/core/gbprinter.c`, `vm_gbprinter.c`, `vm_palette.c`, `palette.c`, `vm_gameboy.c:vm_fade`, and `fade_manager.c` from the pinned MIT engine. The Rust SGB transport implements the [Pan Docs command packet protocol](https://gbdev.io/pandocs/SGB_Command_Packet.html).

## Serial link, camera and projectile instructions

The 76 core programs compare cooperative link exchanges in both directions, clamped lengths and odd-length receives. The comparison harness supplies packet arrival and transmit completion at specified frames. A separate test clocks eight transfers between two Rust VMs and compares the delivered words. Camera comparisons cover animation across passes and compare repaint and pending column writes on DMG and CGB. Projectile comparisons inspect both definitions and the five live pool entries, including velocities, directional animation ranges, and list order after a sixth launch.

The port follows the pinned GBVM MIT implementations in `src/core/vm_sio.c`, `sio.c`, `gb/interrupt_sio.s`, `vm_camera.c`, `scroll.c`, `vm_projectiles.c`, and `projectiles.c:projectile_launch`. Link transport can use the serial interrupt completion callback or poll SB/SC from the frame loop.

## Fonts, dialogue and menus

The renderer handles fixed and variable-width glyphs, control codes, wrapping tile IDs, left-to-right and right-to-left placement, and modal or cooperative input waits. The 82-program corpus includes menus with navigation and cancellation, modal text finalization, and rising button edges. The probes compare tile bitplanes, map cells, menu selection, font state and the inline instruction cursor. Modal tests supply the same pad samples at the hardware read boundary in both runtimes. Source symbols are `vm_display_text`, `vm_set_font`, `vm_choice`, `vm_overlay_wait` and the UI text, window and menu routines in the pinned MIT `src/core/ui.c` and `src/core/gb/ui_a.s`.

## Music and sound playback

Rust implements the five remaining audio handlers, the timer-driven sound-effect player, and hUGETracker playback used by the pinned GB Studio build. The port follows `src/core/vm_music.c`, `music_manager.c:music_play_isr` and `sfx_player.c:sfx_play_isr` in the locked MIT GBVM source. The tracker follows the vendored public-domain hUGEDriver, including its note table, four channel types, subpatterns, effects and cartridge callbacks. The alternate GBT Player configuration has separate compatibility requirements. [Source pin](../../../reference/lock.json) · [Driver provenance](../../../THIRD_PARTY_NOTICES.md#rust-hugetracker-playback)

In the audio fixtures both runtimes service a prescribed number of timer ticks between scheduler passes. The C fixture calls the linked, unmodified music interrupt routine. The comparisons inspect Game Boy sound registers, channel periods, slide targets, note triggers, mute state, playback position and SFX priority. A target-only song supplies its own SM83 callback and writes two sound registers using the arguments received from each driver. These are register and state comparisons in PyBoy. Physical audio output and physical peripherals remain unmeasured. [Portable programs](../../../compatibility/programs/core.json) · [Cartridge callback](../../../compatibility/programs/native-audio.json)

## Final verification

Local verification finished on 2026-12-08 at 21:02:47 UTC, 2 hours 15 minutes 21 seconds after the recorded start. Active time was unmeasured. The owner selected original cartridge routine execution on target and Rust implementations for the instruction handlers.

All 90 shared fixture programs matched C on the host and in the Game Boy emulator. The emulator also matched the target-only tracker callback and the three native instructions. Both negative controls detected the deliberately introduced divergences. The seeded replay matched across 32 programs and 830 dispatches on each of two runs. Formatting, Clippy and workspace tests passed. The pilot ROM rebuilt to its published SHA-256, `691e7eac2418ada7cf7f3b43dea9303d235d741a8e51311ac46d47ba3919ac82`. The separate extended test cartridge occupied 16,319 of 16,384 bytes in fixed ROM.

# V03 · Script startup

The game already initializes VM memory at boot. This step measures the effect of launching the lantern with a fresh execution context and preserving the player's globals. [Plan](plan.md)

The production lantern frame fell from 59,512 to **19,356 active T-cycles**, a 67.5% reduction. C used 6,880 on the same frame. The upper bound for the worst frame was 19,420 against the 56,179 limit. All 66 gameplay frames matched C and P01, including the tile map, pixels and interrupt cadence. The instrumented build also matched game state and the boot-held input check.

Starting a script resets its execution position and stack depth. A second script can read the first script's globals. Each push initializes the next stack slot. A full reset still clears both arrays. The reference behavior comes from MIT-licensed GBVM commit `bd6f41cc5e05cbe6601dcc7f8e2db89bed527fe3`, `src/core/vm.c`, `script_runner_init` (line 658) and `script_execute` (line 682). [Source and measurements](../B02/PROFILE.md)

All four interpreter timings reproduced B02 exactly. Copying eight words still cost 215,368 cycles and the 32-word stack workload cost 262,692. Both exceed the limit. The game occupied 43 fewer fixed-ROM bytes and the observed stack clearance stayed at 6,362 bytes. [Frame and memory measurements](demo.json) · [Interpreter measurements](intrinsic.json) · [Gate results](report.json)

On Apple Silicon with host Rust 1.100.1, run `cargo fmt --all --check`, `cargo test --workspace --locked --offline`, `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` and `make verify-vm verify-generated`. With the [pinned target compiler and PyBoy 2.9.0](../T01/BUILD.md), run `make verify-benchmark verify-demo verify-target-vm verify-viability`. The repeat builds, oracle traces and intentional fault controls passed. The viability command reproduced the two remaining CPU failures.

QA checked the launch semantics against the upstream context lifecycle and verified that the new ROM identities retain all original behavioral checks. No blocking findings.

Local verification closed at 2026-12-08T14:55:19Z. Elapsed time was 540 seconds. Active time was unavailable. Cloud and physical Chromatic verification are pending. [Usage record](token-usage.json)
