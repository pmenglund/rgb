# Inspect, playtest and save games on RGB Arcade

## Purpose and status

A player should be able to build and open the collection in one command, switch games without rebooting and resume progress after powering off. A developer should be able to pause any game and ask Codex what the player saw and what the game believed on that same frame. The first demonstration is a door that the game considers open while the picture still shows bars. The second is an autonomous playthrough of The Lost Raven, with a recording another person can replay.

**Local candidate implemented and tested on 2026-12-23.** The [player guide](../../../examples/multicart-rom/README.md) gives the current commands. The [integration record](../../journal/MC14/PROGRESS.md) distinguishes local software checks from hosted checks, live model trials and physical hardware. The implementation starts at local `main` revision `f509193` after the [first release](plan.md) and [toolchain fix](../../journal/MC05/PROGRESS.md). The [independent review and rechecks](../../journal/MC14/PROGRESS.md#independent-review-and-rechecks) cover save commitments, controller handoff and private recording metadata. The remaining sections preserve the original plan and acceptance conditions.

Work was isolated from the main checkout. Launcher, playtest and save changes were prepared in separate worktrees and checked together on `task/MC07-arcade-inspect`. Shared cartridge work, integration tests and the hardware evidence checker used that same candidate to keep ROM digests and cross-feature tests comparable. No paid model access, device writes or publication were performed.

## What the player will do

Run these commands from the repository root on macOS. The first opens the ordinary image. The second opens a development build with inspection and persistent progress. Both keep the requested menu order.

    cargo xtask multicart --play lost-raven pressure-plate lantern-room
    cargo xtask multicart --play --inspect --save lost-raven pressure-plate lantern-room

Choose with Up or Down and release A or Start to launch. Hold Select and Start together for 30 consecutive game input samples, then release both to return. In Pocket use Space and Return. The menu waits for neutral input and starts on row one. With a valid save, choose Resume or New Game for the selected title. With no save, launch directly. Preserve ordinary build-only use, including two-game collections and existing reset behavior.

With inspection enabled in Pocket, choose **Game → Copy Session Path** and use the local Pocket Model Context Protocol (MCP) server in observer mode. MCP lets a client request a frozen picture and named game values. Playing through MCP requires a headless test project with control enabled or a one-time grant from the player. Read-only inspection must never interrupt play.

## Progress

- [x] 2026-12-23 20:41 UTC · MC06 drafted the plan and verified its baseline, command names, local references and milestone coverage. [Planning record](../../journal/MC06/PROGRESS.md)
- [x] [MC07](../../journal/MC07/PROGRESS.md) verified picture-matched fields, the publication deadline and memory bounds.
- [x] [MC08](../../journal/MC08/PROGRESS.md) shipped all three game objects locally and verified one-command Mac launch and observer attachment.
- [x] [MC09](../../journal/MC09/PROGRESS.md) located the missed redraw at frame 19 and replayed all three offline trials.
- [ ] [MC10](../../journal/MC10/PROGRESS.md) verified the bounded controller, scripted first room, four route controls, independent rules, PyBoy and native viewer replay. A model-directed finish and live door diagnosis await approved budgets.
- [x] [MC11](../../journal/MC11/PROGRESS.md) passed 100 Pocket returns, all directed PyBoy switches and staggered key releases.
- [x] [MC12](../../journal/MC12/PROGRESS.md) passed mapper, session, private persistence, interrupted replacement and replay identity checks.
- [x] [MC13](../../journal/MC13/PROGRESS.md) verified progress for all three titles across independent emulator processes.
- [ ] [MC14](../../journal/MC14/PROGRESS.md) passed local tests, 48 pairs of builds and native Mac checks. Hosted CI and integration remain pending.
- [ ] [MC15](../../journal/MC15/PROGRESS.md) completed the private record checker, synthetic tests and read-only discovery. Physical observations require an authorized device.

## Context and baseline

The launcher is one Rust program linked from source. [build.rs](../../../examples/multicart-rom/build.rs) generates the ordered game table. [lib.rs](../../../examples/multicart-rom/src/lib.rs) selects one entry and calls a function that never returns. The [packer](../../../tools/package-multicart.py) stages an offline workspace, validates linked code and data, installs the image under a lock and replaces the manifest last. It verifies a six-byte table entry comprising name pointer, length and function address. Keep this layout unless its independent validator changes with a reviewed contract.

The current three-game image is 524,288 bytes. Its MBC5 controller maps a fixed 16 KiB bank and a selectable second bank. Keep bank 1 selected except during Raven graphics transfers. The transfer routine and Lantern script must stay in fixed ROM. Preserve their byte checks, Raven's 60 art blocks, stack monitoring and all three standalone games. [MC04](../../journal/MC04/PROGRESS.md) records the baseline ROM SHA-256 `502d8277d79266fde4a94119582611a09d41713c3385c7cf07965a8df2c5e63c` and the original 12 menu orders. Intentional menu and return changes will change the multicart digest. Keep the original evidence and explain each change. Use a decision record and explicit approval for intentional deviations from the project’s compatibility rules.

The handheld uses small blocks of working memory (RAM) for the running game and a read-only image (ROM) for program and artwork. Battery-backed cartridge RAM can preserve game progress when powered off. Pocket is the macOS emulator and also runs headlessly, without a window.

The [Pocket session](../../../pocket/session/src/worker.rs) pairs a finished screen with observed writes. The [inspection decoder](../../../pocket/session/src/inspection.rs) checks a JSON descriptor that names the fields and identifies the ROM by digest. Its version 2 format has two memory slots. The game writes the inactive slot, then sets one selector byte during vertical blanking (VBlank), the interval after the visible picture. The just-drawn picture may belong to the state before the most recent update. A stale or incomplete publication must be unavailable. Never reconstruct this picture from the next tile map.

## Surprises & Discoveries

The final inspected image uses a 59-byte region starting at `0xC695`. Its 1,744 static bytes leave 304 before sprite storage. The display mode in STAT gives a reliable end to VBlank when LY already reads zero. Scanning the save slots requires a blank display. During play, precomputing the effect of the 46 padding bytes on the CRC removed nine missing observations on the six-rune route. The reader still checks the full record independently.


The existing packer's checks passed on the local canonical ROM, its linked executable and manifest. The program has 13,245 bytes left below `0x8000` after its initializer. Static work RAM occupies 1,685 bytes from `0xC000`, leaving **363 bytes** before sprite storage at `0xC800`. Recheck every variant. An 8 KiB save must stay on the cartridge or in the host emulator. It cannot be staged in target work RAM.

Raven's [replay bytes](../../../examples/lost-raven-rom/src/lib.rs) are written before display presentation. Lantern's [ROOM_STATE](../../../examples/demo-rom/src/lib.rs) exists only in a replay build. Neither establishes a frame-matched MCP observation. Pressure Plate already publishes the previous player and latch state in [its named build](../../../examples/pressure-plate-rom/src/lib.rs). [Pocket's prior experiment](../../journal/RP04/PROGRESS.md) found both the correct and faulty standalone doors logically open at frame 16. Booting through a menu changes the frame number.

## Decision Log

**Accepted defaults for this revision.** Keep inspection and battery saves independent and opt-in. Retain a RAM-less build for machines with unknown cartridge support. Use the existing version 2 format first, with an explicit active flag and cleared fields per game. This avoids a protocol migration and retains old recordings. Only propose a more compact descriptor after measuring an actual failure. For a change to previously accepted Pocket behavior, record a short architecture decision with the tradeoffs and obtain the required approval before changing the contract. Treat Raven's score as the number of collected runes, from zero to six. Its game state contains a rune mask and no separate points total.

Use a held shortcut because Start alone already pauses Raven. Save durable milestones and rebuild a safe playable state on resume. Avoid capturing CPU registers, animation, transient combat state or an executing script. Keep automated play in clean, temporary profiles. Continue software work when paid or physical testing is unavailable, with separate pending verdicts.

## Plan of work

MC07 → MC08 → MC09 → MC10 is the inspection and playtesting sequence. MC11 depends on MC08 and can proceed alongside the playtesting work in an isolated checkout. MC12 can start independently after agreeing on the save profile and storage boundary. MC13 joins MC11 and MC12. Complete MC09 and MC10 offline before integration. Their live trials can wait for the final trusted build to avoid paying twice. MC14 retests all features together, including MCP after switching and resuming. MC15 uses the reviewed candidate from MC14. Read-only hardware discovery can happen earlier when the device is available.

### MC07 · Prove one complete frame from menu to switch

Add `--inspect` to [xtask's parser](../../../crates/xtask/src/multicart.rs) and pass a validated build choice through [main.rs](../../../crates/xtask/src/main.rs) and [build-multicart.sh](../../../tools/build-multicart.sh). Keep flags separate from game IDs. Add a small shared crate at `crates/rgb-arcade` compiled without the standard library (`no_std`) for the multicart-only types and publisher. Wire its manifest, [rgb-inspect](../../../crates/rgb-inspect/src/lib.rs), the example manifests, staged workspace, locks and the disposable copy in [verify-multicart.py](../../../tools/verify-multicart.py). Keep the standalone entry points and pinned inputs intact.

Declare a single `_RGB_INSPECT_V2` region below `0xC800`. Generate the writer and field offsets from one declaration in `examples/multicart-rom/inspect-fields.json`. Reuse [named_layout](../../../tools/game_inspection.py) to validate the symbol against the linked executable and bind the sibling `rgb-multicart.inspect.json` to the **final packed** ROM. Include its digest, flags and game order in the manifest. Install ROM, executable, descriptor and manifest as one verified set. Give each flag combination a separate output directory under `target/multicart/`. Leave the unflagged path unchanged and honor `RGB_MULTICART_OUT`. Reject stale siblings, partial publication and mismatched hashes on read.

Implement a small test with Pressure Plate and Lantern as the two selectable games. Start with [menu.rs](../../../examples/multicart-rom/src/menu.rs) and Pressure Plate, leaving unsupported captures explicitly unavailable until MC08. Use `rgb_inspect::publish` with one owner and a wrapping 16-bit update count. Report the cursor that was just displayed, including while confirmation is held. Publish the pre-move room values on the finished picture. Measure the selector cycle, last display write, stack low point and memory layout. A disabled display or missing commit yields no usable game observation.

Add `tools/pocket/test-arcade-inspect.py` and expose it through the proposed `cargo xtask verify-multicart-inspect`. From boot, change rows, select Plate, walk Right then Down with releases and check every frame through the first open door. Require the player at (7, 9), the switch occupied and the doorway at (9, 8) open on the matching picture. Reject a one-frame shift, incomplete slot, wrong ROM, repeated selector, late commit, wrong row and overlapping memory. Confirm the original plain build still reproduces its digest here. Stop for a layout or timing redesign if adding even this publication changes gameplay or display timing.

### MC08 · Inspect all three games and launch from one command

Use stable game IDs independent of row order. The proposed mapping is 0 for no game, 1 for Raven, 2 for Plate and 3 for Lantern. Publish one typed record per completed picture. Clear every inactive payload and set its `active` flag to false. In the menu all three flags are false. During play exactly one is true. Do not interpret an inactive zero as a measurement.

| Object | Fields and units | Independent check |
| --- | --- | --- |
| `arcade` | `selected_index` (zero based), `selected_game`, `active_game`, `phase` (menu, game or save choice) | Cursor pixels and the requested row order |
| `plate` | `active`, `x`, `y` in tiles, `on_switch`, `door_open` | Step on the switch, step off and cross the still-open doorway |
| `lantern` | `active`, `x`, `y` in tiles, `light` level, `script_active` | Press A beside the lantern at (10, 8), see the intermediate light and then the completed script |
| `raven` | `active`, `mode`, `realm`, `room`, `x`, `y` in room pixels, `grounded`, `glide`, `hearts`, `lives`, `checkpoint`, `runes` bit mask, `score` | Check state against the host rules, room transitions, pickups, pause and final rune icons |

Define mode numbers beside [Raven's Game](../../../examples/lost-raven-rom/src/game.rs) and document the ID mappings in [the player guide](../../../examples/multicart-rom/README.md). Publish Lantern's prior player, light and script flag around `end_frame`. In Raven retain the prior displayed state across [video::present](../../../examples/lost-raven-rom/src/video.rs), preserving the existing replay bytes. Check scene loads, sprite transfer, palette writes, sound and display restart. Prepare the inactive slot earlier in the same frame if necessary, keeping the final selector in VBlank. Never extend the decoder's time window to make a late write pass.

Build and attach the observer from the root with the path copied from the Game menu. Substitute the actual private path for the example below. Run the binary through a local MCP client using these arguments. Keep private session paths out of evidence.

    cargo build --manifest-path pocket/Cargo.toml --locked --offline --release --bin rgb-pocket-mcp
    pocket/target/release/rgb-pocket-mcp --observe "/absolute/path/to/session"

Use [Pocket's current tools](../../../pocket/session/src/tools.rs). Call `sessions`, pin a frame with `capture`, then use its `capture_id` for `list_objects`, `get_object` and `screen`. Release it with `release_capture`. Compare `history` across the transition. Test a second observer, old pins that remain immutable within a run, expired pins after replacement, an observer denied control and a controller losing its grant. Verify matching replay in the console and the headless player. Ordinary cartridges still work without a descriptor.

Implement `--play` in xtask by calling the existing `pocket()` after successful packaging. Use a verified immutable copy for launch so concurrent builds cannot swap the ROM and descriptor while Xcode builds. [Player.swift](../../../apps/RGBPocket/RGBPocket/Player.swift) already discovers the sibling by name. Keep the pinned target tools in the build subprocess and Xcode on host Rust. Validate options before building, reject duplicates and unsupported platforms for `--play`, and print the exact artifact path on launch failure. A failed build must never launch a leftover image.

After implementing MC08 run the two proposed commands below from a normal Mac shell. The first must open the menu and expose named fields for the selected game. The second must pass all 12 orders, both observer transports, wrong descriptor cases, the 20 Plate checkpoints, 66 Lantern frames and four Raven routes. Also run the original build-only syntax on Linux. Test a mismatched sibling, missing Xcode and two concurrent launches.

    cargo xtask multicart --inspect --play lost-raven pressure-plate lantern-room
    cargo xtask verify-multicart-inspect

### MC09 · Diagnose and verify the door bug

Extend [test-mcp.py](../../../tools/pocket/test-mcp.py) with a focused `tools/pocket/test-arcade-play.py` driver. Adapt the disposable missing-door mutation in [verify-multicart.py](../../../tools/verify-multicart.py). Suppress only the redraw when the latch changes. Keep gameplay and publication intact. Build separate clean, faulty and restored images and descriptors. Randomize the order and give each trial a neutral ROM ID. Keep fixture labels, expected images and the solution outside the agent's view.

From a fresh headless run select Plate through the real menu. Step one picture at a time using `set_buttons` and `step_frame`. Start at (6, 8), move Right, release, move Down and release. Pin the preceding and first open pictures and a later one. Independently compare the 8 × 8 doorway tile at pixel (72, 64) with known closed and open pictures using the existing neutral palette conversion in [test-multicart.py](../../../tools/test-multicart.py). Require the rest of the contemporaneous control and faulty pictures to agree. Confirm passage by walking Up and Right three times with releases. Count a covered door as obscured, never as proof of a redraw.

The client must report the first open frame, whether the bars remain, the first disagreement or none, and the supporting capture references. Grade against the independent pixel and state trace. Reject a guessed frame, stale or swapped capture, missing previous frame, unknown pixels, absent tool calls or a false diagnosis on the control. Force the negative case to fail the ordinary visual check. Restore the omitted write in the disposable tree and replay the same buttons. The original image and the repaired image must agree, and all 20 checks must pass.

Add `cargo xtask verify-multicart-play --door` as an offline test using real MCP and a scripted client, including the existing stubbed model pattern in [test-live.py](../../../tools/pocket/test-live.py). For live acceptance adapt [live.py](../../../tools/pocket/live.py) in a separate trusted scenario. Ask Codex to diagnose both unlabeled builds with no frame hint. Record live and scripted verdicts separately. A disabled live workflow stays pending.

### MC10 · Complete The Lost Raven autonomously

Start from the menu with empty progress. Let the controller see named fields, screens, control instructions and its own observations. Give it no repository access, route inputs, save edits, raw memory, shell, extra tools or direct network access. Use the existing trusted runner's credential isolation. The model may decide to jump, glide, cast, retry or change direction. It must choose the route while playing.

Avoid a model call per frame. Add a restricted test controller in `tools/pocket/arcade-agent.py` over the existing headless MCP connection. Its proposed action `act(request_id, buttons, frames)` holds an eight-bit mask for 1–60 pictures, stops on a mode or room change, damage, control loss or budget exhaustion, and releases input before returning a pinned observation and the actual frame count. Allow shorter steps for jumps. Keep one outstanding action, derive unique child request IDs, deduplicate retries and keep the original response. A repeated ID with different arguments fails. Never retry a timed-out command with a fresh ID. Release intermediate pins promptly. Stop on ambiguous state, cancellation or loss of control. Test against individual frame steps, disconnects, replayed requests and an attempt to exceed the limits. Keep the public Pocket tool set unchanged. Register only this bounded controller and the read-only view for the isolated Raven client. Grant the controller access to a single disposable headless project.

Exercise the driver first on a short room, then a realm, then all three realms. Require sequential realm victories and `Mode::Credits` with a matching screen. A game-over ending or the final victory card alone fails. Collecting all six runes is optional. Stream the applied input log and selected observations to private evidence as the game runs, since Pocket keeps at most 1,200 pictures. Use [the host rules](../../../examples/lost-raven-rom/src/game.rs) to check the agent's own effective game ticks after dispatch. Compare the ending, room transitions, deaths, rune count and screen checkpoints on independent Pocket replay and PyBoy playback. Use the four [recorded route generators](../../../examples/lost-raven-rom/tests/routes.rs) only as regression controls. A new path need not match any one of them.

Add `cargo xtask verify-multicart-play --raven` to exercise the controller, simulated decisions, known routes, changed-input rejection, timeout and false completion offline. Separately perform one observed end-to-end live attempt with a declared limit. Proposed upper bounds are 90,000 completed pictures, 5,000 actions and one hour per attempt, further limited by the approved cost and token budget. Record failures and incomplete attempts. Keep the cost limit enforced by the trusted runner even if the client stops responding. Only a model-directed finish with verified replay satisfies autonomous completion. Validate the same evidence in the Mac replay viewer.

### MC11 · Return to the menu without rebooting

Change only the multicart entry contract in [the launcher](../../../examples/multicart-rom/src/lib.rs), its generated table and the three game adapters. Use a shared `GameId`, `Exit::Menu` and returning `run` function. Loop in the launcher and let each game return normally so its stack unwinds. Standalone entry points keep their non-returning contract. Recheck symbol lookup and every compiled dispatch address after the change.

Recognize exactly Select + Start before each game's input processing. Start alone must retain Raven's pause behavior. Support Select-first input, consume the chord through release and cancel short holds or extra buttons. Show the shortcut in [the menu artwork](../../../tools/multicart_menu.py) and Pocket help. Test the 29th and 30th samples and a prolonged hold, including title, pause, game over, a running Lantern script and an unlatched door.

Before handing back the controls, finish any save, disable interrupts at the CPU and clear interrupt enables and flags. End exclusive hardware access before reclaiming it. Extend [launch::clear](../../../examples/multicart-rom/src/launch.rs) to silence sound, safely turn off the display, restore bank 1, disable save RAM, reset palettes, scrolling, sprite and tile attributes, and discard stale input. Reinitialize Lantern's static VM on every entry, along with the other games' mutable state. Keep the inspector's selector sequence valid across transitions. Transition frames must never claim stale game data. Repaint the menu once, consume all held keys, and avoid nested calls or jumps into startup code.

Add `cargo xtask verify-multicart-return` and exercise all six directed switches, same-game restarts and 100 uninterrupted game-to-menu returns in one Pocket machine. Repeat every directed pair in PyBoy. Check for growing stack use, unexpected interrupts, silent or stale sound, wrong palettes, stale fields and accidental launches. Compare resumed gameplay from a fresh start to cold entry. Retain hard reset and reopen tests as independent controls.

### MC12 · Add a narrowly scoped save-capable Pocket profile

[Cartridge::new](../../../crates/rgb-emulator/src/cartridge.rs) rejects nonzero RAM codes. [The bus](../../../crates/rgb-emulator/src/bus.rs) and [snapshots](../../../pocket/session/src/snapshot.rs) assume the entire external RAM window is absent. Add only the 512 KiB color MBC5 RAM and battery profile needed here. In the header use `0x1B` at `0x147`, `0x04` at `0x148` and `0x02` at `0x149`, for one 8 KiB RAM bank. Keep the current `0x19/0x04/0x00` profile. These field meanings and the RAM window are specified in Pan Docs [cartridge header](https://raw.githubusercontent.com/gbdev/pandocs/master/src/The_Cartridge_Header.md) and [MBC5](https://raw.githubusercontent.com/gbdev/pandocs/master/src/MBC5.md). Check the pinned source and record provenance before deriving any implementation.

Add bounded RAM storage, dirty tracking and validated import/export at the machine boundary. Implement enable and disable, reads and writes at `0xA000–0xBFFF`, the single physical RAM bank, ROM switching independent of RAM and ignored writes while disabled. Use `0x0A` to enable and `0x00` to disable from the game. Exercise CPU, debugger, borrowed-page and sprite transfer paths. Disabled reads return `0xFF`. [Machine::reset](../../../crates/rgb-emulator/src/lib.rs) retains RAM while resetting controller registers. Replacement validates the new game before discarding the previous one. Reject unsupported mapper, capacity, mode and checksum combinations.

Implement save ownership in [Pocket's session](../../../pocket/session/src/worker.rs), [FFI](../../../pocket/ffi/src/lib.rs) and the Mac player. Use a private Application Support directory keyed by the full final ROM digest. A differently ordered or rebuilt image starts separately. Store a fixed-length image with validated identity and checksum. Flush after a completed save transaction, on replacement and on close. The Mac UI owns file access. The emulator reports a dirty generation to its owner without blocking the emulated frame on disk I/O. Use a single writer lock, same-directory temporary file, durable flush and atomic rename. Reject symlinks, unexpected types, invalid length, wrong digest or a second writer. Surface failures in the UI, keep the original and offer retry. Never silently overwrite a damaged or newer save. No path or file operation is exposed through MCP.

Update [snapshot](../../../pocket/session/src/snapshot.rs), [replay](../../../pocket/session/src/replay.rs) and [JSON contracts](../../../compatibility/rgb-pocket/contracts.schema.json) together. Distinguish no RAM, disabled RAM and enabled bank zero. Bind the exact initial save digest to replay identity before the first input. For a nonblank start use a separately supplied private copy validated by the trusted player. Replay uses disposable RAM, never the player's writable save. Keep existing recordings readable. Never publish raw saves or include them in ordinary MCP evidence.

Run `cargo test --locked --offline -p rgb-emulator`, `cargo xtask verify-pocket-session verify-pocket-contracts` and a proposed `cargo xtask verify-multicart-saves` with a synthetic cartridge first. Demonstrate enabled and disabled memory, reset, reopen, clean replacement, two competing windows, wrong save identity, failed writes and termination during replacement. A recording made from save A must replay from A, reject B before executing and leave both original files unchanged.

### MC13 · Make progress survive power loss

Add `--save` to xtask, staging and the packer. Verify the new header and both checksums against the requested profile. Use the shared arcade crate to encode fixed records on the cartridge. Reserve two 64-byte slots per stable game ID at offsets `128 × (id − 1)` and `128 × (id − 1) + 64`. Each contains a format marker, version, game ID, generation, bounded payload length, payload, checksum and final validity byte. Use little-endian integers, a 32-bit wrapping generation, CRC-32/ISO-HDLC over the header and padded payload, and a final marker of `0xA5`. Freeze known valid byte sequences in tests. Write the older slot, invalidate it first, write the record, read it back and mark valid last. Scan both on load. Choose the newest complete supported generation with defined wraparound behavior. Leave a future version intact and disable writes for that game with a visible explanation. Never reuse another game's data. Do not allocate an 8 KiB target buffer.

Save only changed progress at safe boundaries. Defer writes that cannot finish inside the measured display budget. Explicitly disable RAM afterward. Offer Resume when a valid record exists. New Game requires confirmation before replacing progress, and cancellation leaves it intact. For a blank or unusable record start fresh, report corruption and protect unknown data. Keep these defaults consistent in both emulators.

| Game | Durable progress | Resume test |
| --- | --- | --- |
| Raven | Realm entry, last reached checkpoint, six rune bits, remaining lives, continue-used flag and completion | Restore at the entrance or checkpoint with fresh transient movement, health and music. A continue must still clear the current realm's runes. Completed runs show the credits. Exhausted runs cannot regain a continue by reloading. |
| Pressure Plate | Door latch after stepping on the switch | Spawn safely at (6, 8) with the correct plate and doorway tiles. Verify passage without stepping on the switch again. |
| Lantern Room | Final light level after the script stops | Spawn at the start with matching light, VM global and idle script. An interrupted script must never resume halfway. |

Extend `verify-multicart-saves` with independent Pocket and PyBoy processes. Save all three games, return, re-enter, reset, close, reopen and resume in a different order. Test erased images, every truncated record write, damaged checksums, illegal positions or flags, swapped IDs, future versions, generation wrap and interrupted New Game. Require either a full prior or full new generation at every cut, no cross-game change and a safe blank start when neither exists. Check that plain builds neither touch external RAM nor create save files.

### MC14 · Integrate and verify the candidate

Use the commands below in a clean checkout. Require both two- and three-game orders across plain, inspection, save and combined profiles. Build each twice in fresh directories and compare final ROM digests. Recheck bounds, dispatch, graphics, stack headroom and audio. Keep the full original route matrix and six fault controls. Add cross-feature examples that inspect a restored latch, change games while inspecting, replay from a nonempty save and diagnose both door versions on the combined profile. Repeat the autonomous run on the final combined image if the earlier accepted run used different bytes.

Update [the root guide](../../../README.md), the multicart and Pocket guides, the MCP example project and [the offline workflow](../../../.github/workflows/rgb-pocket.yml). Use target and host containers with the same reviewed image. Run a canonical build and smoke checks on each change. Keep the expensive matrix reproducible locally and on a trusted runner. Verify one normal macOS launch with actual keyboard controls, readable text, audio and reopening after app termination. Log platform limitations separately.

Run independent review after local verification and before staging changes with material risk. Use architecture review for ownership, time and memory, security for controller permissions and storage, QA for fault and replay coverage, and UX for shortcuts and save prompts where warranted. Address findings and rerun affected tests. Require reviewed workflow changes and passing hosted CI on the candidate before integration. Track software, real-model play and hardware separately.

### MC15 · Validate one physical Chromatic

Follow [hardware policy](../../workstreams/HARDWARE.md) and [the existing comparison procedure](../../../compatibility/rgb-pocket/HARDWARE.md). On a trusted Mac reserve one device. Identify the actual model, firmware, CLI, programmable cartridge, mapper, battery-backed RAM, readback, safe reset and capture support. Use the existing diagnostics only for discovery. They cannot establish a multicart pass. With the existing diagnostic fixtures prepared, run `python3 -B tools/pocket/test-hardware.py "$RGB_POCKET_COMPAT/diagnostics"` and `python3 -B tools/pocket/hardware.py "$RGB_POCKET_COMPAT/diagnostics"` on the trusted Mac. Add a separate `tools/pocket/check-arcade-hardware.py` and synthetic tests for the multicart evidence format. Its proposed invocation is `python3 -B tools/pocket/check-arcade-hardware.py "$manifest" "$record"` with the exact candidate manifest and private observation JSON. Require matching hashes and reject missing or reordered observations. No physical action is part of MC06.

**Write gate.** Stop before any write until the owner identifies and allowlists the specific writable cartridge and authorizes the exact candidate and operation. Verify preservation and restoration of any existing game and save before proceeding. Unknown identity, unsupported mapper, unsafe recovery, missing authorization or an unavailable device leaves the affected test pending. Do not experiment with a retail game cartridge. Never run device actions from untrusted PR code. No hardware purchase or modification is implied.

Verify deployed bytes by approved readback. Where that is unavailable, first implement a visible build identifier derived from a specified payload hash excluding the identifier and checksum fields. Bind it to the final digest in the manifest, retest the final bytes in both emulators and obtain approval for those bytes. Keep full readback status explicit.

On the same cartridge boot to row one, choose every title, listen to Raven and enter a new room, cross the Plate doorway and light the lantern. Verify the return shortcut, palette and audio reset, all three progress records across a complete power cycle, Resume and cancellation of New Game. If only the RAM-less image is supported, test that separately and leave persistence pending. Compare screenshots and manual button sequences by visible events. Record firmware, candidate identity, capture hashes, missing frames, manual steps and the first difference. Report manual Chromatic, unattended testing and any original Nintendo hardware as separate verdicts. No device MCP connection is assumed.

## Concrete steps and dependencies

Start at the checkout root. The first two command blocks in this section use existing commands. Run them from the same host shell. Use ordinary Rust and Cargo 1.100.1 for the host and the pinned [T01 setup](../../journal/T01/BUILD.md) for the SM83 CPU. The current Mac installation is under `~/.local/share/rgb/sm83`. Multicart scripts find it automatically. Standalone commands need the target environment. Install Xcode for the Mac window, Python 3.13 and the pinned PyBoy 2.9.0 environment for the second emulator. Prepare the reference archives and locked Cargo caches before offline work. For a new checkout use `cargo fetch --locked`, `cargo fetch --locked --manifest-path examples/multicart-rom/Cargo.toml` and `cargo fetch --locked --manifest-path pocket/Cargo.toml` while online. See [Pocket fixtures](../../../compatibility/rgb-pocket/README.md) for the CPU vectors and compatibility inputs.

Capture the starting point with existing commands. Use a fresh output directory to preserve any player's existing build.

    git status --short --branch
    git rev-parse HEAD
    git worktree list
    cargo xtask --help
    cargo test --locked --offline -p xtask
    python3 -B tools/test-multicart-layout.py
    mkdir -p target
    work=$(mktemp -d "$PWD/target/arcade.XXXXXXXX")
    export RGB_MULTICART_OUT="$work/baseline"
    cargo xtask multicart lost-raven pressure-plate lantern-room
    sh tools/verify-multicart.sh --smoke
    unset RGB_MULTICART_OUT

Expect a 512 KiB image, a manifest identifying three games and successful PyBoy and Pocket checks. On the initial revision verify the digest above. For the combined candidate prepare a fresh schema environment and a shared fixture path in the host shell. On an already activated target shell keep its pins. Otherwise the subshell below selects the documented Mac installation and restores host tools on exit.

    python3 -m venv "$work/schema"
    "$work/schema/bin/python" -m pip install --require-hashes --only-binary=:all: -r tools/pocket/contract-requirements.txt
    export RGB_POCKET_FIXTURES="$work/fixtures"
    (
        set -eu
        . tools/multicart-env.sh
        sh tools/check-target-toolchain.sh
        cargo xtask verify-lost-raven verify-pressure-plate verify-demo verify-starter
        sh tools/pocket/fixtures.sh
    )
    export PATH="$work/schema/bin:$PATH"
    cargo xtask verify verify-pocket
    cargo xtask verify-multicart
    git diff --check

The Pocket suite runs format, tests and Clippy with warnings denied for both workspaces, contracts, game replays, session, inspection, MCP, FFI and evidence checks. Also run `cargo xtask verify-pocket-cpu verify-pocket-compat` for the emulator change with `RGB_SM83_VECTORS`, `RGB_POCKET_COMPAT` and `RGB_EMULATOR_PYTHON` pointing to prepared inputs. Record unavailable fixtures separately. Do not overwrite a baseline or silently change a pin.

**Offline feature checks.** The xtask parser handles scenario options before the generic task list and selects the target compiler only in the cartridge subprocess. Run each at its milestone and repeat the group against the MC14 candidate. These commands must work offline without API keys, device access or the player's save directory.

    cargo xtask verify-multicart-inspect
    cargo xtask verify-multicart-play --door
    cargo xtask verify-multicart-play --raven
    cargo xtask verify-multicart-return
    cargo xtask verify-multicart-saves

## Validation and acceptance

A developer must be able to reproduce a result without trusting model prose. For the door, a successful report has the following shape, with the actual frame derived from the replay.

    control    first open N    plate.door_open=true    bars absent     no mismatch
    faulty     first open M    plate.door_open=true    bars visible    first mismatch M
    repaired   first open N    plate.door_open=true    bars absent     no mismatch

For Raven require the full input log from a blank launch, independently verified transitions through three realms and a matched Credits picture. Re-run the frozen evidence with the existing replay binary from the host shell, supplying the matching directory, ROM and descriptor paths.

    cargo run --locked --offline --release --manifest-path pocket/Cargo.toml --bin rgb-pocket-replay -- "$bundle" "$rom" "$descriptor"

The command must report verification through the recorded final frame. A changed input that alters a checkpoint must report the first divergence. For a nonblank save extend the trusted replay launcher to supply the verified initial copy from MC12. Keep the existing blank-start interface.

Record separate results for offline checks, native Mac play, hosted CI, live door diagnosis, autonomous Raven completion, physical gameplay and battery retention. Record a mismatch as failed. Use pending for a missing service, environment, authorization or device. Live work runs only in a trusted environment with an approved usage budget. Keep [the existing live workflow](../../../.github/workflows/rgb-pocket-live.yml) opt-in and distinct from PR checks. Do not include credentials in a test project, log or result.

## Idempotence and recovery

Run every test in a unique directory. Use deliberate faults only on disposable source or byte copies. If a gate fails, preserve the first divergence and last good build, then fix the cause and rerun the failing case before the wider matrix. Cap infrastructure retries at one after identifying the issue. Never repeat a physical write automatically. If save or image identity is uncertain, leave original bytes untouched and use a fresh isolated profile. Reverting to the earlier RAM-less image must not erase battery data. Keep older recordings with their original ROM and descriptors.

## Artifacts and notes

Write private evidence to `target/multicart/verification/<run-id>/` or a fresh directory under the chosen output root. Record task, baseline, revision, UTC times, observed wall seconds, measured active time, tokens and costs where available, tools, exact commands, decisions, review findings, interventions, failures and next action. Use JSON null for unavailable metrics. Include hashes of ROM, descriptor, initial save and replay, layout measurements, game order, model conditions, test counts, key frames and a first-difference record. Copy only reviewed summaries into the task journal. Keep full screenshots, ROMs, raw inputs, save bytes, serial numbers and private transcripts out of public artifacts. Follow [publication rules](../../PUBLICATION.md) and [licensing guidance](../../LICENSING.md). Never upload a device image or expose a session invitation.

## Outcomes & Retrospective

The canonical combined image has SHA-256 `7020bc7dd2bb2fe4765c3709d17670315c8459480df4c37a4468877e81ff8fe9`. The plain image changed because the launcher now returns, resets owned hardware and displays the shortcut. The standalone cartridges retain their pinned bytes. The final combined image completed a 400-frame switching exercise with a publication on every frame after boot. Every title resumed with its own progress. The noisy first frame before initialization remains explicitly unavailable.

The offline fault retained bars at frame 19 and failed three picture checks. The repaired build passed all 20. A scripted controller reached room one at frame 338. A changed input diverged at frame 5. The known six-rune route was verified through frame 15,884 in the Mac viewer and independently in the host rules and PyBoy. The route was a regression control. Autonomous completion, hosted results and battery retention on a physical cartridge are separate pending outcomes.

*Revision following MC06. The player guide and local task journals supersede the proposed command descriptions above wherever implementation details differ.*
