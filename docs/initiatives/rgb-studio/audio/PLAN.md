# Compose sounds and music in RGB Studio

| Review | Details |
| --- | --- |
| Status | draft |
| Author | Codex |
| Created and updated | 2026-12-29 UTC |
| Accepted by | Not yet |
| Accepted on | Not yet |
| Source | Standalone request to compose sounds and music in Studio and attach them to objects and rooms, following the GB Studio comparison |
| Baseline | `c663c784a770bb22c3c9b4738a9dbdf646fe7f97` · [Planning evidence](../../../journal/AUD00/PROGRESS.md) |

**Start with an empty song and a blank sound. Finish with a game you can hear in Pocket.** An author can do this offline, without importing files, writing Rust or running an external tracker. Both editors, room audio and object audio are required for the first complete release.

Build first for the [Objects starter](../../../../examples/pressure-plate-rom/templates/objects/README.md). Keep game decisions in Rust. Studio lets the author choose what plays when those decisions occur. This draft extends the [accepted Studio intent](../INTENT.md), [specification](../SPEC.md) and [plan](../PLAN.md), especially R10, and preserves the [Rust rules agreement](../../rgb-dsl/PLAN.md). The [Objects plan](../objects/PLAN.md) remains a draft. Its implemented editor and compiler are the baseline. No reviewed document changes status here.

## The first session

1. Choose **Sounds → + → New Sound**. Name it Cell chime. Draw two short steps, adjust the second step's pitch and decay, then listen. Duplicate it as Denied and change the ending.
2. Choose **Music → + → New Song**. Name it Harbor. Draw a phrase, add percussion, duplicate the pattern and vary its ending. Arrange the patterns and set the loop. Make a second track called Power online.
3. Select **Rooms → Dock → Audio**. Play Harbor on entry. Set Intake to the same track. Walk through the door and hear the phrase continue across the room change.
4. Create a Power Cell pickup and place it at (6, 9) in each room. Under **Interact → Success**, choose Cell chime. Set **Locked** to Denied. Give only the Intake placement a different sound and **Play → Power online**. Use different grant masks for independent rewards. Give the cell a requirement when testing the locked branch.
5. Change the shared sound. Dock updates and Intake keeps its exception. Choose **Listen in room** to hear the effect against that room's track. **Reset Field** restores just the sound. Undo, save, reopen and **Play & Inspect**. Select the pickup to see which branch ran and what the player heard.

## What the author edits

Add **Sounds** and **Music** to the existing [library](../../../../apps/RGBStudio/RGBStudio/Library.swift). Each section has its own disclosure state, nested folders, search, keyboard navigation, New, Duplicate, Rename and Find Uses. Each asset shows duration, channels and compiled size. Find Uses distinguishes default bindings, inherited placements, local exceptions and room events. Jump to the exact event and back. Reassign all affected references in one reviewed edit before deleting an in-use asset. Show locked or missing uses that prevent the edit.

### Sound editor

**New Sound** opens an empty, finite sequence with a time ruler and an instrument inspector. Presets are optional starting points. An author can build a sound one step at a time.

- **Compose.** Pick a pulse, wave or noise voice. Insert a note, a timed rest or a cut. Drag an edge to set duration. Select, move, duplicate, split and remove steps with the pointer or keyboard. Show time in ticks and milliseconds. Keep the first version to one active voice per effect, with an explicit cut when changing channels.
- **Shape.** For pulse, edit pitch, duty, volume and envelope, with sweep on pulse 1. For wave, draw 32 four-bit samples and choose a hardware output level. For noise, edit clock, divisor, width and envelope. Show only legal controls for the selected voice. Display the actual quantized pitch or duration as it will play.
- **Listen.** Play from the cursor, play once, temporarily loop a selection or stop. Audition a step and compare against a selected room track. Set Low, Normal or High priority and show which music channel the effect borrows. A preview loop never turns a game effect into an endless sound.

### Music editor

**New Song** opens a silent pattern, an order list containing that pattern, editable instruments and a tempo control. Start with four channels, two pulse voices, wave and noise. The author can complete an entire arrangement in either view.

| View | Editing behavior |
| --- | --- |
| Piano roll | Select a channel and instrument. Draw, resize, move, copy and transpose notes on a snapped grid. Show other channels as optional guides. Use a percussion lane for noise. |
| Tracker | Enter notes, instrument numbers and supported effects by keyboard. Move through rows, select ranges, insert cuts, copy, paste and clear. Highlight the same cursor and selection when switching views. |
| Instruments | Edit the same hardware parameters as the sound editor. Audition in isolation. Show every pattern using an instrument. Duplicate to vary one phrase without changing other uses. |
| Arrangement | Add, repeat, reorder and remove pattern references. Distinguish **Edit shared pattern** from **Make unique**. Set tempo, loop start and end of song. Show elapsed time and the current order, row and tick. |
| Playback | Play from the cursor, pause, stop, loop the pattern or the song, mute and solo. Seek by reconstructing instrument and held-note state. Mute and solo are listening aids and do not change the cartridge. |

Use one row model for both views. Propose 64 rows per pattern, a positive integer number of music ticks per row, and one note onset per channel per row. An empty cell sustains the current voice, a cut ends it and a new note retriggers it. Resizing a note produces the corresponding cut unless the next note replaces it. Show conflicts before overwriting adjacent notes. Start with volume and cut effects. Keep room for more effects without silently approximating unsupported commands.

Both editors use the project draft and its undo history. One drag or paste is one undo step. Support Save, Discard, reopening, keyboard-only editing, accessible names for position and value, and recovery from external edits. Stop audition on close, project switch or launch of Pocket. Opening a project stays silent.

## Bind audio to events

Give object events and room entry two independent fields, **Sound** and **Music**. Room departure has a sound field only. Show Listen, Open Asset and the source of each effective value. For object instances, **Inherit** follows the definition, **Silent** suppresses its sound and **Continue** clears an inherited music command. Reset or promote either field or the whole event through the existing [object inspector](../../../../apps/RGBStudio/RGBStudio/Objects.swift). Preview affected and skipped instances. Changing a shared sound asset affects every reference to it. **Duplicate and assign here** creates a private variation.

| Selection | Available events in the first release | When they fire |
| --- | --- | --- |
| Room in Rooms or World | On Enter, On Leave | Entry has a music policy and optional arrival sound. Leave offers a departure sound. Preview the destination and any conflicting door action in World. |
| Pickup, switch, NPC, door, beacon | Interact → Success or Locked | Once per accepted interaction, after the rule validates. A second deliberate press may produce another cue. A held button, dialogue page or redraw cannot. |
| Sentry | Hit Player | Once on the actual collision that applies damage. Preserve the starter's hit sound as the default. |
| Custom behavior | Declared Rust events only | Show the handler and its supported fields. For unknown code, offer Open Code and describe the missing binding. Never infer an event from its name or rewrite custom handlers. |

Extend the same interface later to player movement, defeat, trigger areas and dialogue typing when a template publishes those events. Keep the separate Guards example as the R10 regression. Its existing Rust unlock handler must still play exactly once.

### One soundtrack for the game

**Rooms** choose **Continue**, **Play a track** or **Silence**. **Play** preserves the playhead if that track is already running. Offer **Restart** as an option on Play. A track loops at its authored loop point unless played once. Show Continue as silence when there is no previous track, including a cold start.

**Objects** can Continue, Play, Restart, Stop, Return to room music or Play once. A looping override lasts until superseded. Return starts the room's resolved base track from the beginning. Play once temporarily replaces playback, then returns to the base track from its beginning, or silence. Keep just one temporary track. A new Play, Restart, Stop, Return or room transition cancels the temporary track. Continue on a non-door event leaves it alone. No stack of interrupted songs.

| Situation | Resolution |
| --- | --- |
| Successful door to another room | Capture the source room, slot and branch before moving. Resolve the destination's base music, then apply any explicit door action to that result. Dispatch only the final command. Continue on the door lets the room decide. |
| Room set to Continue | Carry forward the prior ongoing track or silence as the new base. If a temporary cue is playing, carry its underlying base instead. |
| Locked door or rejected interaction | Locked plays only its own branch. Invalid references or an invalid transition apply no changes. Neither fires Leave or Enter. |
| New game, Start or saved game | Resolve the final room after loading. Initialize its music once from the beginning. Play arrival on a fresh start, suppress it on restore. Save no playhead or audio state in battery data. |
| Reset in place, collision respawn, same-room door | No Leave or Enter. Keep music running unless the actual hit or door explicitly changes it. Dialogue and screen refreshes also preserve playback. |
| Pause, resume, stop | Pause freezes transport and silences output. Resume restores the current voices. Stop music leaves the effect playing. Closing gameplay stops both. |

For effects, choose one request per update by priority. Break ties in order of triggering object, arrival, departure, then stable event order. Silent contributes no request. An equal or higher priority winner replaces the active effect. Suppress lower priority requests without queuing them. Borrow only the needed hardware channel, keep the song clock moving and restore the **current** instrument, waveform and note when released. Apply soundtrack changes before the winning effect so a door chime survives a simultaneous track switch. Surface suppression and the winning source in the preview and inspection trace.

## Project and runtime design

**Authored files.** Keep the existing v3 `assets/studio.json` world intact. Add one versioned `assets/audio.json` to audio-capable Objects projects. A single file simplifies transactional saves and source control of the first small games. Give it a separate 1 MiB maximum, a bounded decoder and limits on expanded patterns, rows and steps. Verify the limits with real projects before freezing the format. Split into files per composition only if the measurements require it. The [world compiler](../../../../tools/rom/src/assets.rs) already caps the world at 128 KiB and the [author helper](../../../../tools/studio/src/author.rs) caps requests at 1 MiB. Use a separate versioned audio operation with bounded length-prefixed sections for world, audio and edit data. Avoid expanding source bytes into JSON integer arrays. Keep existing limits for existing operations.

| Record | Persisted information |
| --- | --- |
| Sound | Stable ID, name, priority, voice settings and timed steps |
| Song | Stable ID, name, tempo, song-local instrument and pattern IDs, row data, ordered pattern references and loop point |
| Binding | Stable room ID, definition ID or placement ID, event key, optional sound selection and optional music action. Distinguish absent fields from explicit Silent or Continue. |
| Editor settings | Folders and organization in `.rgb-studio/settings.json`. Local zoom, selection, preview state and playhead stay out of game data. |

Resolve definition defaults and sparse placement overrides alongside [object compilation](../../../../tools/rom/src/objects.rs). Legacy projects without audio support keep their existing Confirm, Denied and hit behavior. Require the new file for an audio-capable starter so a missing file fails visibly. On explicit adoption seed equivalent editable effects. Reject duplicate IDs, dangling references, invalid instruments, out-of-range timing, unsupported events and unbounded loops in effects. Support partially composed, unbound drafts. A bound empty song or effect should point to the offending asset before play.

**One compile path.** Add an audio compiler under `tools/rom/src/` used by Studio, the packaged CLI, tests and export. Resolve stable IDs to a compact room and slot lookup after final room ordering. Pack only referenced audio, deduplicate shared contents and emit a separate generated audio binary and a host-only ID map. Never consume the apparent spare bytes in [ten-byte object slots](../../../../tools/rom/src/studio.rs#L281). They already carry room and scrolling data. Report per-asset costs, remaining bank space and the exact failing allocation. Reject overflow before publishing a build.

**One playback implementation.** Prototype a fixed-memory Rust core behind a small command, tick and register-write interface. Keep game rules independent of the player. The current [SDK effect](../../../../crates/rgb-game/src/lib.rs#L386) uses pulse 2. The [extended VM](../../../../crates/rgb-vm/src/audio.rs) schedules effects at 256 Hz and [tracker](../../../../crates/rgb-vm/src/tracker.rs) updates at 64 Hz. Evaluate extracting the reusable parts behind adapters for VM and native data. Keep VM opcode handling, native routine pointers and script callbacks outside authored playback. Compare cost against [The Lost Raven's native approach](../../../../examples/lost-raven-rom/src/lib.rs). Preserve the VM's timing and existing compatibility tests. Do not require an entire VM in each native game.

**Timing and banking.** The [starter loop](../../../../examples/pressure-plate-rom/templates/relay/src/lib.rs) keeps the world bank mapped. The [screen](../../../../crates/rgb-game/src/lib.rs) can wait through transfers. Drive audio from a measured hardware clock independent of rule updates, redraws and dialogue. Prefer a bounded buffer filled at safe mapper boundaries, with no interrupt reading through a displaced world reference. Measure the longest refill gap, buffer cost and interrupt cost during scrolling, LCD reloads and saves. If this cannot fit, review the bank and clock design before enabling the feature. Never silently drop ticks.

**Preview and inspection.** Run the same player against the [emulator sound hardware](../../../../crates/rgb-emulator/src/apu.rs) through a narrow trusted adapter. Use [Pocket's audio output](../../../../apps/RGBPocket/RGBPocket/Audio.swift) as the Mac playback reference. Audition draft data without executing project code. Include the compiled track, originating room, placement, event, logical update, audio tick, accepted or suppressed request and borrowed channel in an optional bounded inspect trace. Preserve the source digest for jumps back to Studio. Label dropped observations and stale builds. Keep instrumentation out of release ROMs.

## Delivery order and exit checks

### AUD01 · Prove playback on the target

**Start here.** Runtime and compiler owners build an original synthetic fixture with four active channels, alternating patterns, a loop and a competing effect. Compare the shared player proposal with the native approach. Check [HAL](../../../../crates/rgb-hal/src/lib.rs), [target](../../../../crates/rgb-target/src/lib.rs), timer ownership, bank safety and packaging. Agree on the compiled format, resource budgets and public SDK boundary with the integration owner before dependent changes.

**Exit.** Record the chosen approach, tick-to-time conversion, bounds and rejected options. Demonstrate uninterrupted playback through a scrolling room, dialogue, save and full redraw. Trace channel recovery including wave memory, equal-priority replacement and a rejected low priority request. Report ROM by bank, RAM, stack, worst observed tick cost, frame timing and input response against the silent fixture. Block rollout on broken timing, underflow or exceeded budgets.

### AUD02 · Add the library, compiler and safe project storage

**Depends on AUD01.** Implement the paired validator, compiler, lookup table, ID map and version negotiation. Extend [Project](../../../../apps/RGBStudio/RGBStudio/Project.swift), [transactions](../../../../apps/RGBStudio/RGBStudio/Transaction.swift), [build inputs](../../../../apps/RGBStudio/RGBStudio/BuildInputs.swift), [library operations](../../../../tools/studio/src/library.rs), [starter generation](../../../../crates/xtask/src/starter.rs) and [distribution](../../../../tools/package-rgb.py). Add the new source to digests, private staging, export and conflict checks. Exclude generated audio from staging and [live change detection](../../../../tools/native/src/launch.rs). Keep stable references through rename, room reorder, duplicate, relink, Make Unique and delete. Show all resulting changes in one undo step.

**Exit.** Compile the same source twice and compare bytes. Move an object across rooms and verify its override follows it. Rename a track and reorder rooms without changing music assignments. Test invalid IDs, oversized inputs, links outside the project, cancellation, a concurrent edit and a failed second file write. Verify recovery restores both files and retains the draft. Removing editor settings leaves CLI playback unchanged.

### AUD03 · Compose sounds and bind them in a playable game

**Depends on AUD02.** Add `SoundEditor.swift` under `apps/RGBStudio/RGBStudio/` for the Sound editor, trusted preview and both room and object sound fields. Extend the [starter rules](../../../../examples/pressure-plate-rom/templates/relay-rules/src/rules.rs), [interaction adapter](../../../../examples/pressure-plate-rom/templates/relay-rules/src/interaction.rs) and [Objects game](../../../../examples/pressure-plate-rom/templates/objects/src/game.rs) through an audio-aware variant. Keep ordinary Relay and Relay Rules behavior intact. Use a validated outcome to select one effect, replacing the starter pulse only where bound. Separate the cause of entry from the act of loading a room.

**Exit.** Compose, audition and reopen a multistep sound with a rest. Verify exact step durations and register writes. Run the two-cell inheritance test, reset and promote one field, and undo. Exercise success, locked, held A and a sentry hit separately. Request arrival, departure and a door chime on the same crossing. Check that no legacy pulse doubles the new effect.

### AUD04 · Compose songs in both views

**Depends on AUD02 and the AUD03 preview interface.** Add `MusicEditor.swift` alongside the Sound editor, a shared note model, instrument inspector, transport and arrangement. Use the same timing conversions in preview and compilation. Keep cursor changes outside undo history. Editing a repeated pattern updates every occurrence unless made unique.

**Exit.** From a blank song, author two patterns using all four channels. Repeat one, change just the last occurrence, add a loop and audition it. Enter notes in each view, inspect them in the other, resize across a cut, undo and reopen. Verify exact rows, instruments, order, held notes, cuts, tempo, loop tick and identical compiled bytes. Check cursor playback against playback from the start and verify mute and solo leave output files unchanged.

### AUD05 · Connect the soundtrack to rooms and objects

**Depends on AUD03 and AUD04.** Add room music in Rooms and World, per-event music in Objects, Listen in room, transition resolution, SDK commands and inspection links. Extend [rule observations](../../../../tools/native/src/rules/observe.rs) beyond pulse periods and supply audio assets to the [private rule runner](../../../../tools/native/src/rules.rs).

**Exit.** Complete the first session. Keep the unmodified [smoke route](../../../../examples/pressure-plate-rom/templates/objects/tests/smoke.json) passing. In a separate fixture have Dock grant Lamp 1 and Intake require Lamp 1 and grant Lamp 2. Skip Dock's pickup, cross and try Intake for Denied with Harbor still playing. Return for Dock's cell and cross again. Expect Harbor to continue until Intake's successful pickup switches to Power online exactly once. Also test a locked door, a new destination track, an overriding door, a one-shot returning to the destination base, explicit Stop, a reset and a saved game in Intake. Check first and last ticks and the absence of duplicate events. In Pocket, pause on the result and trace the winning and suppressed sounds back to their actual sources.

### AUD06 · Ship safely and prove the result

**Depends on AUD05.** Ship a matching starter, SDK, compiler, CLI and Studio bundle. Offer **Enable Audio in a Copy** to recognized Objects projects. Check [starter recognition](../../../../apps/RGBStudio/RGBStudio/Conversion.swift) and all affected game and build files before replacing anything. Show the proposed changes. Opening an older game never migrates it. Refuse unsupported tool combinations before editing or building. Let custom games adopt the SDK explicitly. Keep the original copy usable as rollback.

**Exit.** Open an unchanged v3 project, compare its original cartridge assets and saves, adopt audio in a copy and replay its old save. Test a modified handler and a mismatched tool bundle. Build a fresh project outside the checkout from installed tools. Check preview, inspected and production builds independently. Verify the [Guards regression](../../../../examples/pressure-plate-rom/templates/guards/tests/smoke.json) with A, B, D, C, C and another update. Only the first C unlocks the chest and plays the effect. Require independent review and CI before integration.

## How to verify delivery

Run these baseline commands from the repository root with cached Rust dependencies. Add tests for the new compiler, player and author operations to the owning packages. The [AUD00 log](../../../journal/AUD00/PROGRESS.md) records what actually ran during planning.

```sh
cargo test --locked --offline -p rgb-game -p rgb-vm -p rgb-emulator
cargo test --locked --offline --manifest-path tools/rom/Cargo.toml
cargo test --locked --offline --manifest-path tools/studio/Cargo.toml
```

For integration use a Mac with Xcode, a graphical session, the pinned target and reference toolchains, PyBoy and the matching installed `rgb` on PATH. Extend the [Studio verification script](../../../../tools/studio/verify.sh) with the new fixtures and run the following from the repository root. If extracting playback code, also run `cargo xtask verify-generated` and `sh tools/verify-native.sh` against the pinned reference.

```sh
RGB_STUDIO_TARGET_CLI="$(command -v rgb)" cargo xtask verify-studio
cargo xtask verify-pocket
cargo xtask verify-starter
```

In a fresh directory run `rgb new --template objects harbor`. Open that project, complete the first session, save and add a route exercising both rooms. Run the following inside `harbor`.

```sh
rgb build
rgb test --rules
rgb test --compare
rgb stats --frames 300 --json
rgb play
```

- **Separate decisions from sound output.** Record expected event keys, source IDs, update numbers, music positions and effect winners in the host fixture. The [scenario runner](../../../../tools/native/src/scenario.rs#L293) currently discards audio. Add a bounded capture test using the emulator's sample drain. Compare preview and cartridge register writes for a known start tick, then verify channel activity, pitch, onset, duration, loop boundary, restoration and silence in the samples. Inject a wrong cue and a missed tick to prove the tests fail.
- **Check what people hear.** Listen on the Mac to each editor and to the route in Pocket. Check the last note, device interruption, pause and resume, and no sound after Stop. Keep host, emulator, Mac output and physical Chromatic results separate. A hardware run remains pending until an authorized device and test cartridge are available.
- **Retain evidence.** Keep original test data, deterministic inputs, tool versions, build hashes, compact traces, editor screenshots, measured budgets and failures in the owning task journals. Compare against the same route without audio. A sampled peak alone cannot prove a worst-case limit. Follow [publication rules](../../../PUBLICATION.md).

## Decisions for review and later work

1. **First release.** Recommend the Objects template, one global track, one competing effect at a time and one voice at a time within each effect. This keeps conflicts predictable. Layered effects, crossfades and adaptive arrangements would require new channel and memory budgets.
2. **Source format.** Recommend the native audio document for composition. Next add version-checked UGE import and export, with a supported-feature report, round-trip fixtures and explicit rejection of unsupported effects or native routines. Add Game Boy VGM, FX Hammer and bounded WAV conversion separately. Convert explicitly selected source data to project assets. Never retain external paths or copy a save file into build inputs. MOD support and music-triggered game events need separate compatibility decisions.
3. **Implementation gate.** AUD01 decides whether the existing tracker can be shared affordably. No resource limit, new SDK contract or old-project migration is approved by this draft. Review any required divergence with the integration owner.

### References and provenance

Use GB Studio's [music editor](https://www.gbstudio.dev/docs/assets/music/music-huge/), [audio events](https://www.gbstudio.dev/docs/scripting/script-glossary/music-sound-effects/), [sound assets](https://www.gbstudio.dev/docs/assets/sound-effects/) and [prefabs](https://www.gbstudio.dev/docs/project-editor/prefabs/) as interaction references. The following pinned sources informed the design only.

| Reference | What to compare |
| --- | --- |
| GB Studio v4.3.3, `7d49d5d36739b3a68b2fc302019eb9bd473b93da`, SPDX MIT | [Sound event fields and compile](https://github.com/chrismaltby/gb-studio/blob/7d49d5d36739b3a68b2fc302019eb9bd473b93da/src/lib/events/eventSoundPlayEffect.js) and [script builder lines 3071–3191](https://github.com/chrismaltby/gb-studio/blob/7d49d5d36739b3a68b2fc302019eb9bd473b93da/src/lib/compiler/scriptBuilder/scriptBuilder.ts#L3071-L3191) for asset resolution and event commands |
| GBVM, `bd6f41cc5e05cbe6601dcc7f8e2db89bed527fe3`, SPDX MIT | [music_load and music_play_sfx](https://github.com/chrismaltby/gbvm/blob/bd6f41cc5e05cbe6601dcc7f8e2db89bed527fe3/include/music_manager.h) and [music_play_isr](https://github.com/chrismaltby/gbvm/blob/bd6f41cc5e05cbe6601dcc7f8e2db89bed527fe3/src/core/music_manager.c) for channel priority, timer and bank behavior |

Follow [licensing](../../../LICENSING.md), [the pin and exclusions](../../../../reference/lock.json) and [the existing Rust tracker notices](../../../../THIRD_PARTY_NOTICES.md#rust-hugetracker-playback). Retain file-level provenance for reused logic. The documented tracker files do not clear bundled libraries, sample songs or other reference-only files for redistribution. Use original fixtures with recorded rights.
