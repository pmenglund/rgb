# Build RGB Arcade as one selectable Game Boy Color cartridge

A player should be able to put one cartridge in a Chromatic, choose **The Lost Raven**, **Pressure Plate** or **Lantern Room**, and play without reflashing. Resetting the console brings the menu back. A developer should be able to build that exact image once and try every selection in RGB Pocket.

**Status · Implementation and local verification complete. Hosted CI and physical testing pending.** The [build guide](../../../examples/multicart-rom/README.md) describes the implemented commands. The milestone links below track local results separately from hosted CI and hardware.

## Player and developer experience

From the RGB root in the target shell, the build command is

    cargo xtask multicart lost-raven pressure-plate lantern-room

It prints the path to `target/multicart/rgb-multicart.gbc`. From the Mac host shell, launch it with the existing `cargo xtask pocket target/multicart/rgb-multicart.gbc`. A fresh boot should show the following screen at 160 × 144 pixels.

    RGB ARCADE

    > THE LOST RAVEN
      PRESSURE PLATE
      LANTERN ROOM

    UP/DOWN  CHOOSE
    A/START  PLAY
    REBOOT FOR MENU

The first row starts selected. A new Up or Down press moves one row and wraps at the ends. Holding a direction never repeats. Ignore opposing directions and mixed direction/confirm presses until released. A fresh A or Start press chooses the highlighted game. Wait for all buttons to come up before handing over. Holding Start must leave Raven on its title screen until the next Start press. A reset or reopening the cartridge returns to row one and clears the previous run. Normal in-game controls and title screens stay intact.

## Scope and decisions

This is a collection compiled from RGB's three known source projects. Each standalone cartridge expects its own startup code at the same address. The [MBC5 memory controller](https://github.com/gbdev/pandocs/blob/master/src/MBC5.md) always maps the first 16 KiB at `0x0000–0x3FFF`. Simply joining finished ROM files would leave the first game's startup code in charge. Give one Rust program ownership of startup and let it call one selected game for the rest of that boot.

Use a single Game Boy Color (CGB) profile for every selection. The [header selects color mode at boot](https://github.com/gbdev/pandocs/blob/master/src/The_Cartridge_Header.md). Raven needs that mode, so the two original monochrome (DMG) games must draw their four shades in color mode. Keep the standalone DMG products available.

Assume the first release accepts two or three distinct IDs in caller order. All three games are required for final acceptance. Build only the requested games and omit Raven's art when absent. Use the same 512 KiB format for every combination to keep one path through Pocket. Exclude arbitrary ROM imports, external save RAM, an in-game exit shortcut, a hardware-test entry, new MCP fields and firmware changes. These can be considered separately after the collection works. No new compiler, custom linker, emulator extension, hardware purchase or cartridge write is part of this work.

## Plan Layout

This file owns the sequence and acceptance criteria. The [MC00 journal](../../journal/MC00/PROGRESS.md) records the planning baseline. Use a separate `task/<id>-<slug>` worktree for each implementation milestone. Start from the previous accepted change and check for concurrent edits. Before cross-project changes, agree the entry points, staging paths and checks with the integration owner. Keep this plan updated at each handoff, especially Progress, Surprises and Discoveries, Decision Log and Outcomes and Retrospective.

For MC01–MC04, append concise observations to `docs/journal/<id>/PROGRESS.md` and machine-readable results to `docs/journal/<id>/<run-id>.json`. Before each experiment record the question, input commit, command, measurement and stop rule. Then record UTC start/end, wall time, tool versions, hashes, observations, failures, interventions and next action. Use `null` for unmeasured time or usage. Integrate through reviewed task branches after CI. Retain the plan and compact journals in Git. Keep ROMs, link products, screenshots and logs in ignored `target/multicart/` or private `evidence/`. Review the diff before integration and follow [publication rules](../../PUBLICATION.md).

## Progress

- [x] 2026-12-13 22:08 UTC · MC00 scoped the three games and checked the clean `a119803` baseline.
- [x] 2026-12-13 22:14 UTC · Checked the linker, game loops, graphics banks, Pocket loader and existing replays. Recorded the feasibility tests below.
- [x] 2026-12-13 22:28 UTC · [MC01](../../journal/MC01/PROGRESS.md) · Prove all three games can start from one link without memory conflicts.
- [x] 2026-12-13 22:34 UTC · [MC02](../../journal/MC02/PROGRESS.md) · Ship a playable menu and deterministic ordered builds for the supported combinations.
- [x] 2026-12-13 22:40 UTC · [MC03](../../journal/MC03/PROGRESS.md) · Reproduce the standalone gameplay in both emulators and catch deliberate faults.
- [ ] 2026-12-13 22:59 UTC · [MC04](../../journal/MC04/PROGRESS.md) · Documentation, regression checks and local reviews passed. Owner review of the workflow and hosted CI are pending.

Physical Chromatic verification has a separate pending verdict. It does not block an emulator-verified build.

## Context and constraints

Read [the project instructions](../../../AGENTS.md) and the documents named there before starting. Work from the repository root. Keep a host shell for Cargo, formatting and Pocket, and a target shell for the Game Boy CPU (SM83). Follow [T01 setup](../../journal/T01/BUILD.md) and [the toolchain lock](../../../reference/rust-target.json). Use the pinned Rust-Z80 compiler, `cargo-gb`, LLVM tools and `RGB_EMULATOR_PYTHON` set to the pinned PyBoy 2.9.0 environment. Use Python 3.13 for asset generation. The host Pocket suite uses Rust 1.100.1. Prepare locked dependencies and the reference archives needed by `verify-demo` before offline tests.

The intended layout has 32 banks of 16 KiB each. [Pocket's cartridge loader](../../../crates/rgb-emulator/src/cartridge.rs) already accepts 524,288 bytes with header bytes `0x143=C0` (color only), `0x147=19` (MBC5), `0x148=04` (size) and `0x149=00` (no cartridge RAM). These values are hexadecimal. Treat the [4 MB Codex cartridge specification](https://openai.com/supply/product/modretro-codex-cartridge/) as a capacity reference only. Compatibility of the actual cartridge with this build remains unverified.

**Bank 0** must hold the startup and interrupt vectors, code that changes banks, everything that code uses before restoring bank 1, and Lantern's 12-byte `ROOM_SCRIPT`. [FixedScript::linked](../../../crates/rgb-target/src/lib.rs) binds the script to its actual fixed address. The [native example](../../../examples/native-rom/src/lib.rs) demonstrates placing data in `.text.rrt0`. Check symbol extents in the linked executable (ELF), including any ROM initializers for writable data.

**Bank 1** normally occupies `0x4000–0x7FFF`. The pinned linker accepts a flat first 32 KiB. Ordinary code and read-only data may occupy that second half only while bank 1 is mapped. [Raven's transfer function](../../../examples/lost-raven-rom/src/video.rs) already lives in fixed ROM, selects an art bank, transfers graphics and restores bank 1. Inspect the compiled instructions between the mapper writes, including compiler-generated helpers and constant loads. No interrupt, call or fetch from the displaced code may run there. Keep the ninth bank bit zero. Keep Raven's interrupts disabled. Lantern enables its own vertical blank interrupt only after dispatch.

**Banks 2–31** hold Raven's 60 scene blocks, two 8 KiB blocks per bank. [The existing packer](../../../examples/lost-raven-rom/pack.py) puts scene `n` at `32768 + n × 8192`. Preserve the sprite data in view 48 and the last card in view 59. For builds with Raven, validate all used art ranges against the independently built standalone art. Fill unused space deterministically with `0xFF`.

**Work RAM and stack** need a separate check. A prior V13 Lantern fixture had 1,675 bytes of zero-initialized storage beginning at `0xC000`. Recheck that figure in MC01. Raven currently uses `0xC100–0xC19F` for sprite copies, `0xC200–0xC211` for game state, `0xC220` for a color, `0xC2FF` for panic and `0xC300–0xC313` for text. Its transfer routine also uses high RAM at `0xFF80–0xFF89`. The stack grows down from `0xE000`. A combined build must explicitly separate those ranges. Do not rely on one game's Rust globals being dormant.

## Plan of work

### MC01 · Prove one shared program can play all three games

**Baseline.** Build the standalone games in a clean worktree before editing. In the target shell run

    sh tools/check-target-toolchain.sh
    cargo xtask verify-lost-raven verify-pressure-plate verify-demo
    shasum -a 256 target/lost-raven/lost-raven.gbc target/p02/pressure-plate.gb target/p01/rust/lantern-room.gb

Preserve the three files and their ELF maps in a fresh private run directory. Raven’s ELF lives in `examples/lost-raven-rom/target/`. The other two ELFs sit beside the packaged ROMs. Compare them with [LR01](../../journal/LR01/run.json), [the reviewed demo hashes](../../../compatibility/rgb-pocket/production.json) and the current source revision. Resolve drift before attributing a difference to this work. A missing compiler, emulator or reference archive is a setup failure. Record it separately.

**Build.** Create `examples/multicart-rom/{Cargo.toml,Cargo.lock,header.toml,build.rs,src/lib.rs}` and `tools/build-multicart.sh`. Follow [the existing temporary workspace preparation](../../../tools/prepare-target-workspace.sh). Stage an isolated workspace with all three example source trees so Cargo can resolve even inactive path dependencies. Include their assets, `demo/room.json`, `tools/room-assets.py` and the needed local crates. Strip nested workspace declarations only in the staged manifests. Keep the compact `rgb-vm` with default features off and its native bank build script disabled as in the demo. Use the pinned `gb-rt`, size optimization and whole-program link-time optimization. Make game crates optional path dependencies. The pinned `cargo-gb` invokes `cargo build` without passing a feature list. Set the default feature list in the **staged multicart manifest only** to enable exactly the selected dependencies. Invoke `cargo gb build` in the staged collection crate. Pass a validated order through `RGB_MULTICART_GAMES` in the staged build. Have `build.rs` check it against enabled games, emit `cargo:rerun-if-env-changed=RGB_MULTICART_GAMES` and generate the selection table in `OUT_DIR`. Check an offline locked build and reject lock drift after `cargo gb build`.

Keep each game's rules, music and renderer in its existing crate. Add an opt-in `multicart` feature to each example and expose `pub fn run() -> !` in its `src/lib.rs` for that build only. The exclamation mark means control stays in the selected game. Gate the existing entry attribute and panic handler so the collection has exactly one of each. Keep each standalone crate's default static library behavior. Use Rust library output (`rlib`) for game dependencies in the staged workspace only. Avoid rewriting gameplay source in the staging script. Prove standalone hashes still match after each change. If an edit perturbs a pinned game, isolate the adapter further before continuing.

**Memory proof.** Try a collection-only Raven layout with the sprite buffer at `0xC800`, replay bytes at `0xC900–0xC911`, color at `0xC920`, panic at `0xC9FF` and text at `0xCA00–0xCA13`. Derive the sprite copy routine's source-page byte from the new buffer address in `video::setup`. Keep the standalone addresses unchanged. Pass these ranges to the replay readers explicitly. Reject any overlap with linker allocations, the high RAM routine or the measured stack. Measure stack high-water use with an emulator trace or guarded test build during the deepest routes and report the remaining bytes. Never place a guard inside live state. Use `llvm-size -A`, `llvm-nm -n -S` and `llvm-objdump -d` on the combined ELF to establish ROM bounds and check `transfer`. Keep the script in the fixed section and compare its linked bytes to `demo/room.json`.

**Play before polishing.** Build one provisional image with a minimal three-way selector, actual Raven art and the shared handoff described in MC02. Start `tools/package-multicart.py` and both test drivers here with just the full three-game order. Extend these same files in MC02 and MC03. Run these *new* checks from the root in the target shell.

    sh tools/build-multicart.sh lost-raven pressure-plate lantern-room
    sh tools/verify-multicart.sh --smoke

From three fresh boots of the same hash, reach Raven's first playable room from the title and change scene, open the Pressure Plate gate, and light the lantern through its two updates. Verify in PyBoy and Pocket using real button inputs. Capture a frame before and after each event. Report fixed and switched ROM ranges, static memory, lowest observed stack address, display timing and bank restoration.

**Decision rule.** Continue only when the critical code fits bank 0, the flat image including initializers fits 32 KiB, all RAM ranges are disjoint and each boot works. If fixed placement fails, explicitly place only the critical code and script in the existing fixed section and let ordinary resources use bank 1. If the flat region overflows, try sharing duplicate room tiles and moving menu-only graphics to unused art padding with a checked layout and fixed-bank copy. Preserve every used art byte and describe any reserved gaps in the manifest. If necessary move Raven's scratch area higher only after remeasuring the stack. Stop after one measured retry per failing constraint. Record the failing section, excess bytes or first bad frame and propose a revised design before changing the linker, mapper, emulator limits or gameplay.

### MC02 · Finish the menu, packer and build command

Build `src/menu.rs` and `src/launch.rs` in the new example. Use a small original tile font, a visible cursor and a high-contrast four-shade palette. Keep all text within 20 columns and 18 rows. Test the input function `advance(selection, previous, current, count)` on the host. Start disarmed until a neutral sample. Generate one ordered list of labels and game functions from the validated IDs so the displayed order and dispatch cannot drift. A non-returning `launch(game: GameId) -> !` owns the transition.

Release the menu's hardware access before giving it to a game. Disable interrupts, clear pending interrupt flags, silence audio, select bank 1 and turn off the display during vertical blank, the interval between displayed pictures. Reset scrolling, window, sprite memory, video bank and tile attributes. Initialize the monochrome rooms' background palette with equal red, green and blue levels of 31, 21, 10 and 0 in the CGB's five-bit channels. Leave the video bank at zero. Check that Raven reloads its own colors, sprites and score. Verify the safety assumptions on `Dmg::claim` in `crates/rgb-target/src/lib.rs`. Use a collection-specific adapter for compatible registers if needed. Keep color-only initialization outside the ordinary DMG frame writer.

Finish `tools/package-multicart.py`. Reuse Raven's `export.rs`, `art.py` and packing functions to generate the same scene data. Keep its standalone fixed-window check intact. Validate the combined flat ELF separately, preserve all of banks 0 and 1, append only the required scene ranges and padding, set the final size code and recompute both checksums. Independently verify the header, game order, bank bounds, art offsets, gap fill, linked script and RAM reservations before installing the local files. Store `rgb-multicart.elf` and `manifest.json` with the ROM. Include ordered IDs, input hashes, tool revisions, section and reserved ranges, art hashes, header fields, byte length and final SHA-256. Omit timestamps and absolute paths from deterministic files.

In `crates/xtask/src/main.rs` handle `multicart` before the normal multiple-task loop, like `pocket`. Add the help text, a typed ID parser and tests. Pass validated arguments to the build script individually. Register `verify-multicart` in `SCRIPT_TASKS`. Missing, single, repeated, unknown or path-like IDs and extra task names must exit 2 with usage and the three valid IDs before writing anything. Stage output in a fresh directory. Replace the last good set only after validation, and preserve verification runs separately.

Exercise the canonical command, a changed order and a two-game build without Raven. In the target shell run the following *new* commands.

    cargo xtask multicart lantern-room pressure-plate
    cargo xtask multicart pressure-plate lost-raven lantern-room
    cargo xtask multicart lost-raven pressure-plate lantern-room
    sh tools/verify-multicart.sh --smoke

For each image compare the shown labels, order and launched games with the arguments. Confirm no unrequested entry is reachable. Measure boot-to-menu and release-to-first-picture times in completed frames and cycles. Set finite timeouts from MC01 observations and record their rationale. Reject a frozen display even if no new frames arrive.

### MC03 · Replay the actual multicart in two emulators

Extend `tools/test-multicart.py`, `examples/multicart-rom/tests/pocket.rs` and `tools/verify-multicart.sh` to cover the full suite. Follow [Raven's verification script](../../../tools/verify-lost-raven.sh) to compile the host probe with the same Rust compiler as `rgb-emulator`. Load with `Machine::load(rom, CGB_ENTRY)` and use PyBoy in color mode. Both must boot the same packaged ROM at normal entry. Drive only joypad input. Never inject a selection or a game state into memory.

The full `cargo xtask verify-multicart` builds the canonical order twice in independent directories on the same host and compares ROM and deterministic manifest bytes. Compare the ROM hash across hosts. The manifest includes a digest of host-dependent ELF symbol names. Run the three invalid size cases (zero, one and more than three IDs), duplicate and unknown ID cases against a previous good build and confirm its files stay identical. Exercise all 12 ordered pairs and triples with a short navigation and dispatch test. Check cursor wrapping, holding buttons across startup and selection, neutral release, invalid combinations and a fresh boot after each game. Verify the menu visually against expected labels and cursor positions derived independently from the requested IDs. Run the long checks once per emulator on the canonical image.

**The Lost Raven.** Use `examples/lost-raven-rom/tests/{routes.rs,replay.py,pocket.rs}` as the reference. Adapt the starting point and address lookup in the multicart harness. Align at the title and sequence 82 after selection. Replay `six`, `bare`, `return` and `retry`, check the 17 state bytes at every game tick and the panic marker, match the reference scene captures and verify music activity and the 200 post-continue sound checks. Verify bank 1 after each transfer. Check the standalone reference as well as agreement between emulators.

**Pressure Plate.** Reuse `ROUTE` from [the visual test](../../../tools/test-pressure-plate.py) and the [20 checkpoints](../../journal/P02/replay.json). Check the closed door blocks, the plate at (7, 9) opens it, the player reaches (10, 8), and the wall and pillar still block. Compare the actual tiles and completed pictures on every step and release. A held direction moves once.

**Lantern Room.** Match `demo/room.json` and [the existing C comparison](../../../tools/test-demo.py) over the 66 replay frames. Align once on the ready room. Check the exact script bytes, blocked moves, input sampling, two-stage light and the delay between a tile write and its visible picture. Check one vertical blank interrupt per gameplay frame in PyBoy. The harness must handle the 64 recorded inputs and two final release frames. The production cartridge needs no debug writer. Run the unchanged standalone C/Rust comparison alongside it.

Normalize emulator colors to five bits per channel before comparing pixels. For monochrome references map the four source shade indices through the chosen neutral palette. Keep original timing and pixel expectations intact. Exclude menu wait time from gameplay totals. Capture the first failing frame, preceding input, game ID, ROM hash, register and bank observations, expected and actual state and screenshots. Fail if a route times out or skips a checkpoint.

Prove the tests can fail using disposable variants. Swap two dispatch targets, corrupt a late Raven view, prevent bank restoration, supply an overlapping RAM range, damage a checksum and omit the door redraw. For a late art fault, include a route or direct layout check covering the damaged block. Recompute checksums for gameplay mutations so the intended check catches each fault. Never modify a reference or a user's existing ROM.

### MC04 · Verify integration and document local use

Add the command, menu controls, reset behavior and limits to `README.md` and `examples/multicart-rom/README.md`. Keep the new command additive. Document how to identify the selected ROM by hash. Add host parsing and layout tests to the normal test path. Arrange an offline multicart build and emulator check in an owner-reviewed CI job using the pinned compiler and PyBoy. Ensure the job actually runs the new verifier. The existing Pocket workflow uses a separately reviewed revision for orchestration. Preserve that trust boundary, keep hardware out of PR jobs, and retain only approved summaries and hashes.

Run architecture and QA review after implementation and local verification, before staging. Ask about bank-switch execution, memory ownership, feature isolation and missed replay regressions. Resolve actionable findings, rerun affected checks and record the outcomes. CI must pass on the integration candidate. A locally passing run is a separate result.

## Validation and definition of done

The fastest host loop after MC02 is `cargo test --locked --offline -p xtask`. During target work use `sh tools/verify-multicart.sh --smoke`. The decisive *new* validator is `cargo xtask verify-multicart`. Run the final checks from the root in the target shell with a fresh fixture path, then use the same absolute fixture path in the host shell.

    cargo xtask verify-lost-raven verify-pressure-plate verify-demo verify-starter
    cargo xtask verify-multicart
    export RGB_POCKET_FIXTURES="$(mktemp -d)/fixtures"
    sh tools/pocket/fixtures.sh
    printf '%s\n' "$RGB_POCKET_FIXTURES"

In the host shell export `RGB_POCKET_FIXTURES` to the printed path. Use the [Pocket setup](../../../compatibility/rgb-pocket/README.md) for host dependencies. The starter and inspection tests guard against breaking the shared Pressure Plate template. The Pocket suite includes the existing MCP test.

    cargo fmt --all --check
    cargo test --workspace --locked --offline
    cargo clippy --workspace --all-targets --locked --offline -- -D warnings
    cargo xtask verify verify-pocket
    git diff --check

Format and lint the separately staged target crates with the pinned tools too. Open the verified file on a Mac using the launch command above. Confirm all labels are legible, choose every game, listen to Raven, check both room palettes and reopen the file to select again. Report a missing graphical environment separately.

**Software acceptance** requires a reproducible image and verified layout, successful menu and game checks in both emulators, no standalone ROM hash drift or weakened oracles, an accurate usage guide, resolved reviews and passing CI. Keep `target/multicart/verification/<run-id>/summary.json` with per-game and per-emulator results, resource measurements and links to private evidence. Distinguish smoke, full replay, Mac app and hardware results.

**Hardware follow-up** starts only when the owner has identified and allowlisted a writable cartridge and authorized the specific write. Follow the [hardware workstream](../../workstreams/HARDWARE.md), verify mapper and firmware support, protect existing games and saves, and confirm the image identity. On the same cartridge boot each game, repeat the three smoke actions, check sound and power-cycle back to the menu. Record device, hash, observations and manual steps. Leave this pending otherwise. Keep the image private while startup-header redistribution remains unresolved.

## Recovery

Use a fresh temporary workspace per attempt. Abort before replacing good output if any input, linker check, packing step or comparison fails. Keep the last complete build accessible and label failed runs separately. Reproduce the smallest failing order with the recorded inputs. If a standalone digest changes, compare its ELF against the pristine baseline and restore isolation before proceeding. Do not change pins to make a new result pass. Record any proposed intentional divergence in an architecture decision and seek approval first.

## Surprises and Discoveries

The limiting question is which bytes the CPU can see at the same time. [LR01 measured 9,199 fixed bytes](../../journal/LR01/run.json) for Raven alone. The pinned linker allows a 32 KiB program, but only 16 KiB stays mapped during art loads. Adding standalone file sizes would count padding and shared startup code more than once. MC01 measured a 15,538-byte prototype. The finished selector and games extend into bank 1. The compiled transfer remains entirely within bank 0. The [planning record](../../journal/MC00/run.json) identifies the linker, startup and local evidence checked.

The room replay tools assume their own DMG headers, fixed startup sequences and palette conversion. Reuse their input and expected behavior through a new driver. Passing the combined image to those scripts unchanged would test the wrong cartridge format.

## Decision Log

**2026-12-13 · Planning assumptions.** Build a source collection in one CGB-only image, choose two or three games in CLI order and return by reset. This keeps a single boot mode and avoids requiring each game to unwind its hardware state. Preserve Raven's existing 512 KiB art layout because Pocket accepts it today. Confirm capacity with MC01 before menu work.

**2026-12-13 · Memory policy.** Prefer a single normal link with a fixed bank-switch routine and explicit scratch reservations. This makes memory safety checkable without assuming all code fits 16 KiB or that dormant game variables can be overwritten. Keep the current standalone behavior and hashes as independent controls.

**2026-12-13 · Integrated checks.** Inspect each compiled menu entry against the corresponding Rust symbol and linked label before publishing the image. Publish the manifest last and verify the ROM and ELF together under a shared lock. Keep the PR's prepared toolchain and networked downloads separate from the candidate. Run the added smoke checks inside an offline host container and retain only a workflow-generated JSON summary in private CI.

## Outcomes and Retrospective

The three-game ROM is playable in PyBoy and RGB Pocket. The first prototype used 15,538 bytes. The final program uses 19,523 bytes and leaves the transfer code and Lantern script entirely in bank 0. The minimum observed stack pointer was `0xDF87`, leaving 5,491 bytes above the title prompt. All three standalone images matched their original byte sequences.

The final selector adds a checked label and target table and initializes the panic marker on launch. These changes account for the new digest after MC03. The final Mac check reached Midgard with music, opened the Pressure Plate gate and lit the lantern. Reopening the same image returned to row one. The [build guide](../../../examples/multicart-rom/README.md) covers playing and reproducing the result.

## Next action

Have the workflow reviewed by the owner and run hosted PR checks before integrating. Physical cartridge testing requires a separate allowlisted device and write authorization.

*2026-12-13 · Initial proposal. The memory and color-mode checks come first because they determine whether the existing tools can deliver this collection.*
