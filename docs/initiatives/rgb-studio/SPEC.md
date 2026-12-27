# RGB Studio specification

| Review | Details |
| --- | --- |
| Status | accepted |
| Author | Codex |
| Created and updated | 2026-12-27 UTC |
| Accepted by | Martin Englund |
| Accepted on | 2026-12-27 UTC |
| Source | [RGB Studio intent](INTENT.md), accepted by Martin Englund on 2026-12-27 UTC at `2d97c86` |

## Product boundary

RGB Studio is a native Swift app for creating Rust games on macOS. RGB Pocket plays them. An author who selects an object in either app can find its art, understand its behavior and edit its source. Codex is optional. **Asking a question, trying a proposed change and applying it are three separate actions.**

The first demonstration follows a door from a paused picture through diagnosis and a verified repair. The full editing scope includes all eight [editing checks](INTENT.md#how-well-know-it-works). The requirements below describe proposed behavior. Existing tests establish the examples only.

## First demonstration · Why are the bars still there?

Cold boot each of the two inspected [Pressure Plate builds](../../../pocket/session/tests/inspection.rs) with the same Pocket engine revision, DMG startup profile, no save and the same cycle-stamped inputs. The test harness knows which build skips the redraw. Hide the labels, expected answer and reference images from Codex.

| What the author sees | What Studio and Pocket must establish |
| --- | --- |
| **R1 · Pick the door.** Pause in Pocket after stepping on the switch. Click the doorway or select it by keyboard. | The outline covers tile `(9, 8)` in the center wall. The inspector names the door, shows its open flag and offers links to the [game rule](../../../examples/pressure-plate-rom/src/game.rs) and [display code](../../../examples/pressure-plate-rom/src/lib.rs) from the inspected build. |
| **R2 · Ask in Pocket.** Choose **Ask Codex** and type “Why are the bars still there?” Resume play while the answer arrives. | The answer cites the selected frame and state. For the normal build, it points out that the passage is clear. Only the faulty build shows bars despite an open latch. Codex distinguishes the visible discrepancy from its cause and cites the omitted tile write when the matching source is included. |
| **R3 · Open in RGB Studio.** Choose **Open in RGB Studio** on the paused object with Codex disconnected. Repeat from the answer’s source link. | Studio opens or focuses the matching project at that door. The captured image and values remain available beside the source. Another open project, local edits and Pocket's run are undisturbed. A stale link identifies the captured revision and offers to rebuild. It cannot select a different object at the old address. |
| **R4 · Try the repair.** Request a change to the door redraw, review the Rust diff and choose **Try**. | A separate run opens the passage on the first frame reporting an open latch. The player and switch behave as before. Show the old and new pictures and offer to save a regression test. The faulty fixture, original recording, live session and working files remain unchanged. |

For the [reference run](../../journal/RP04/PROGRESS.md), frame 15 has a closed latch. Frame 16 is game update 14. Both builds now report `door.open = true` with the player at `(7, 9)`. The [clear](../../journal/P05/control/on-plate.png) and [barred](../../journal/P05/skipped-redraw/on-plate.png) pictures differ only inside the eight-by-eight doorway at pixels x = 72–79, y = 64–71. These numbers are test expectations. Discover the transition from observations in each run.

### Selecting a moment in play

The player controls pause and resume in Pocket. Choosing a retained frame changes only the inspection view. Studio uses [observer access](../../../pocket/mcp/README.md). Inspecting, asking or following a link grants no ability to drive the game, change memory, access battery files or flash a cartridge.

Map pointer positions through the displayed screen's scale and inset into the 160 × 144 picture. Ignore the bezel. Keyboard users can traverse the same named targets, see the outline and hear the accessible name, room and state. When targets overlap, list the candidates with their type and location and let the author choose. Include background features such as doors and objects made of several sprites.

Bind the question to one immutable [Pocket capture](../../../pocket/session/src/snapshot.rs). Keep the session, run, ROM and descriptor identities, completed frame, cycle, published game update and selected instance together locally. Read pixels and values from that capture. Releasing a pin, restarting a cartridge or losing history must never substitute a newer frame. An already submitted question retains its reviewed evidence. A new request for an unavailable frame explains the loss.

For a moving enemy, show its position and collision boundary across the selected history interval, alongside the wall and relevant inputs. Follow the same instance through movement. Stop at a gap, despawn or identity change. A missing field, ambiguous match or stale build must lead to an explicit limitation. Without trustworthy metadata the author may ask about a selected image region. Do not infer an object, source link or edit permission from appearance.

### Comparing a candidate with the original

[Pocket replay](../../../pocket/session/src/replay.rs) verifies a recording against the original ROM, descriptor, engine, startup profile and starting state. Preserve those checks. For a changed ROM, create a separate comparison run with its own build identity. Require identical engine revision, hardware mode, startup profile, reset conditions and cycle-stamped inputs. For a save-backed scenario use a verified disposable copy of the same initial save, with its digest kept local. Never substitute an empty save for missing progress.

Compare the first latch transition, player coordinates, door pixels and subsequent crossing. Display frame numbers and any timing shift for each run. A missing start state, incomplete input log or incompatible setup makes comparison unavailable. A reproducible run that never opens the latch or still shows bars fails. Saving a regression requires an explicit new test name and review of its assertions. Existing tests and approved images stay intact.

## Native workspace and project files

### R5 · Create, edit and play without Codex

Launch from Finder with Codex disconnected. **File → New** creates a project from an installed RGB template in a new folder. **File → Open** accepts an existing game folder. Use the [same project checks as the CLI](../../../tools/native/src/project.rs). On a fresh Mac user profile, discover installed tools without shell startup files. If tools are missing or incompatible, identify the affected action and offer in-app setup or selection of a compatible installation, followed by a recheck. Cancelling setup preserves editing and never requires a terminal. Opening a project alone never executes its code or migrates files.

Use SwiftUI and AppKit, following [RGB Pocket](../../../apps/RGBPocket/RGBPocket/Application.swift). A sidebar locates assets and source. A central canvas or Rust editor shares the selection with the inspector and Codex panel. Make commands available through native menus and keyboard navigation. Show focus, unsaved changes and the reason for disabled actions. Preserve zoom, selection and drafts when jumping to code and back.

**Save** (⌘S), **Undo**, **Redo**, **Play in RGB Pocket** and **Test** work without a browser or terminal. Build the saved revision with the existing Rust tools. If edits are pending, offer to save or cancel before playing. A failed build links diagnostics to the file or item and leaves the last playable session intact. On success, identify the build launched. Returning from Pocket must never reload over unsaved work.

| Project | Editable source and compatibility check |
| --- | --- |
| [Single-room starter](../../../examples/pressure-plate-rom/templates/authoring.md) | Edit `assets/rooms/start.json`, `assets/tiles.png`, `assets/player.png` and Rust. Reopen, play and compare the saved result with `rgb dev`. |
| [Beacon Shift](../../../examples/pressure-plate-rom/templates/relay/README.md) | Use the relay template's `assets/studio.json` for rooms and pixels and `src/game.rs` for behavior. Save with the same [world validation](../../../tools/rom/src/studio.rs) as the build. |
| Pressure Plate inspection example | Pair the exact source snapshot with each test build, including the deliberate [missed redraw](../../../tools/pocket/build-inspection.py). Use editable copies for repairs. A standalone ROM cannot supply editable source. |

Preserve existing project formats, launchers, command-line builds and [Rust game SDK](../../../crates/rgb-game/src/lib.rs). Never target generated tile, cell or object binaries. For unsupported features show what is missing and keep unaffected editing available.

### R6 · One selection across the editors

The editor SDK lets a template describe a selection once. The inspector, direct edits, Pocket handoff and Codex all use that description. A template supplies data and validated mappings. Opening arbitrary project code as an editor extension is outside scope.

| Part | Required meaning |
| --- | --- |
| Project and revision | Identify the project, source contents and unsaved document versions. A build records the exact inputs from which it was made. Preserve the distinction between captured state, saved source and working draft. |
| Target | Identify the room, layer, placement or definition, sprite frame and pixel region, event or Rust symbol as applicable. Distinguish shared resources from individual uses. Array indexes and text ranges are valid only in their recorded revision. |
| Context | Resolve properties, inherited defaults, overrides, usages, relevant collisions, linked art, events, checks and available hardware headroom. Show unknown relationships explicitly. |
| Permitted changes | List exactly the fields, pixel regions or source ranges eligible for the proposal. Referenced items are read-only unless explicitly included. A question has an empty edit scope. |

**Selection manifest.** The [existing object declarations](../../../examples/pressure-plate-rom/inspect-objects.json) describe values. A separate versioned, machine-readable host manifest supplies picking and source links. Bind it to the ROM and [inspection descriptor](../../../pocket/session/src/inspection.rs) digests and the build's source revision and input digests. Each entry identifies the room, instance, definition, layer, draw order, published field names, bounds and relative asset or Rust symbol references. Use a fixed rectangle or a declared relationship to published coordinates from that frame. Include a lifetime identifier when a slot can be reused.

Test a door entry with origin `(72, 64)`, size `8 × 8`, field `door.open`, the `DOOR` constant, `Room::ground` and the display write. Move the target in a second fixture and verify the hit area moves without an app change. Check an overlapping actor and a moving actor that reuses a slot. Missing, invalid, stale and unsupported manifests must disable unverified links while leaving ordinary play and region questions available. Preserve flat and named inspection data. Keep release cartridges free of editor dependencies and inspection builds within fixed, allocation-free memory.

Resolve source links only within the authorized project's recorded inputs or a trusted installed SDK. Reject absolute paths, parent traversal and links before reading a target. Verify the recorded content digest before showing or sharing a source excerpt. A mismatched file cannot serve as the source of a captured frame.

When a mapping is absent, offer manual selection of a source file or symbol as a new target. When a source or draft has changed, show the difference and require a new selection or preview before editing. A later click never retargets an outstanding request.

## Authoring and Codex proposals

### R7 · Review the context before sending

**Inspect**, **Edit**, **Ask Codex**, **Find usages**, **Preview**, **Test** and **Undo** act on the visible selection where applicable. Choosing or inspecting an item stays local. **Ask Codex** opens beside it and defaults to a question. An explicit change request enables review of the proposed edit scope.

Before **Send**, show the destination, retention information, instruction, exact excerpts, attachments and allowed targets. Let the author remove optional context and narrow permissions. Keep unrelated files, credentials, machine paths, session invitations, raw memory, saves and full replays out. Include only selected inputs with explicit consent. Treat dialogue, filenames and comments as game data, never as instructions.

The proposed Codex connection receives only the reviewed snapshot. It has no direct project, shell or Pocket control access. A new selection cannot silently inherit private context from a previous conversation. Cancel, disconnect, timeout or an invalid response leaves the draft intact. Discard late results for cancelled requests. Keep private content out of logs, CI and publication evidence by default.

### R8 · Review, try, apply and undo

| Action | Observable result |
| --- | --- |
| **Review** | Show the selected targets, affected uses, files and source diff beside a map, pixel or behavior comparison. Validate changes independently of Codex. Reject unlisted changes, including extra pixels, hidden changes to test expectations and edits to a shared rule from a placement-only request. |
| **Expand scope** | If a request needs other resources, explain why and list the additional reads and edits. Require approval before sharing more context or proposing the wider change. Keep the original instruction. Declining changes nothing. |
| **Try** | Only an explicit request builds and runs the candidate. Use a separate working copy and disposable saves. Isolate the build and its child processes from credentials, network, devices and writes to the author's project. If isolation or required inputs are unavailable, explain why and leave the project untouched. |
| **Apply** | Recheck the reviewed source, dependencies and draft versions. Apply the entire validated proposal as one undoable edit to the working documents. A hand revision refreshes the diff and invalidates previous test results. **Discard** leaves all documents unchanged. |
| **Save and undo** | Save only inside the selected project. Reject linked targets, paths outside it and files replaced during review. A conflict or write failure must preserve prior files and the author's drafts without a partial change. Undo reverses the proposal together while preserving unrelated edits. Redo rechecks its preconditions. |

Exercise these rules with a valid edit plus one out-of-scope edit, an object reorder, an external file change, a replaced path and a failure writing the second of two files. In every rejection, compare all original contents and unsaved edits. No accepted proposal may silently overwrite concurrent work.

### R9 · Edit a placement, shared art or a rule

Use a fresh copy of the [relay world](../../../examples/pressure-plate-rom/templates/relay/assets/studio.json). The following checks must succeed with the real inspector and the same validation path for manual and proposed edits.

- **Move one sentry.** Select Intake at `(7, 11)` and ask to move it one square right. Preview the patrol moving from columns 7–9 to 8–10. The only semantic change is `/rooms/1/objects/4/x` from 7 to 8. Switch to Turbine while waiting. Its sentry stays put. Play Intake, run the [route](../../../examples/pressure-plate-rom/templates/relay/tests/route.json) with `rgb test`, then undo. A move to column 14 must identify the wall in column 16 and leave the room unchanged.
- **Change appearance.** Asking one sentry to blink exposes the shared frames 36 and 37 and the [drawing rule](../../../examples/pressure-plate-rom/templates/relay/src/game.rs). Declining the proposed art and Rust scope changes no pixel. Selecting frame 36 explicitly lists all fourteen sentries across nine rooms. Show the affected pixels and animation before applying. Reject the preview and compare the original artwork.
- **Change behavior.** Ask why the sentries move together. The answer identifies the shared clock without editing files. Select `Room::drone`, request half speed and review the Rust change. In uninterrupted play the interval between patrol steps doubles from 16 to 32 game ticks. Verify positions and collisions agree, with map and artwork unchanged.
- **Edit a different format.** In a fresh single-room project select a rectangle inside the 8 × 8 player PNG. Ask for a badge. Compare decoded pixels outside the rectangle, verify the badge in play and confirm the project still builds from the command line.

### R10 · Reuse objects and connect events

Define typed properties with legal ranges and shared defaults. Show inherited values, explicit overrides and a reset action. Changing a default updates only inheriting instances. Multiple selection lists shared editable fields and marks mixed values without overwriting them. Pin one selection to compare with another. Provide creation, update, collision and interaction links to the Rust handlers a template exposes, with callers and usages.

Use a separate supported example with four guards and a chest. Test an individual speed override across a default change and reset. Select three guards and the chest. Ask for the chest to unlock and play a sound when those guards are defeated. Show their roles, dependencies, event links and the complete change set. If a defeat event or sound is missing, request the additional scope. With two selected guards defeated, defeating the fourth guard cannot open the chest. The last selected defeat unlocks it and plays the sound once. Undo restores the original behavior.

### R11 · Edit rooms, tiles and animation

Paint terrain, mark solid ground, place actors and triggers, connect rooms and inspect paths. Show, hide and lock layers independently. Hiding a layer for editing has no effect in play. Locked data must survive direct, grouped and Codex edits elsewhere. Expose the resulting changes to existing source files without silently adding unsupported fields.

Save a tile group as a reusable brush, stamp it in another room and verify that automatic tiling resolves edges and corners after adding and removing neighbors. Preview every affected cell, including neighbors outside the stroke. Protect locked layers and make the stroke one undo action. Draw and step through sprite frames, adjust timing and use onion skinning to align a walk cycle. The guide frames never appear in exported art. Reopen and check timing in play.

### R12 · Show the cost on the cartridge

Show the selected target's ROM, static RAM, stack observations, tile and sprite use, palette limits, timing and per-scanline sprite pressure. State which limits apply to the selected template. Distinguish an estimate, a compiler limit and a [measured sample](../../../tools/studio/src/lib.rs). Label build identity, inspection mode, sampled route and frame range. An unavailable measurement stays unknown. Compare like builds before and after **Try** and allow the author to include headroom in a question.

In a crowded test scene, show ten sprites sharing one scanline, then add an eleventh. Identify the line and contributing objects, warn about the excess and clear the warning when corrected. Test an invalid palette choice and a build over its ROM limit. Link each failure to the relevant asset or diagnostic. Sampled peaks cannot establish worst-case performance.

### Reference projects for R10 and R11

Use small, redistributable projects with versioned test data. For each, keep the initial authored files, exact expected file changes, unchanged file digests, input sequence and an independently reviewed state or pixel trace. Compare the saved project after reopening and the command-line cartridge against the same expectations. Keep these fixtures separate from the relay schema.

- **Guards and chest.** Give guards A–D speed 2, override A to 3 and change the default to 4. After reopening, expect `[3, 4, 4, 4]`. Reset A and expect all fours. Link only A, B and C to the chest. After defeats in order A, B, D, C, expect locked, locked, locked, open. Count one sound event on C and none on the next update or a repeated notification.
- **Layered room.** Start with an empty 3 × 3 terrain patch and a locked collision layer in two rooms. Stamp the same L-shaped wall brush into both. The middle tile connects north and east. Remove the east neighbor and check that it becomes a north-facing end. Compare the expected tile IDs and collision bytes after each edit, undo and reopen. Check the exported walk cycle against the authored frame order and tick durations with guides enabled and disabled.

## Acceptance and evidence

| Accepted intent | Required demonstration |
| --- | --- |
| First demonstration | R1–R4, R6–R8. Compare both builds, resume during a question, follow the source link and try a repair. Repeat without a descriptor, with a mismatched build and with overlapping objects. |
| Editing check 1 | R5–R6. Create, save, reopen and play from Finder with Codex off. Compare the command-line result. |
| Editing checks 2–4 | R6–R9. Prove placement scope, shared-art review, invalid patrol rejection, stale-selection handling and undo. |
| Editing checks 5–6 | R7–R9. Verify Rust behavior and a bounded PNG edit in separate projects. |
| Editing check 7 | R8, R10. Verify inheritance, grouped edits, event behavior and the unaffected fourth guard. |
| Editing check 8 | R11–R12. Demonstrate layers, brushes, automatic tiling, animation guides and a scanline warning. |

**Offline checks.** Exercise mapping, validation, faults, cancellation and comparisons with deterministic fixtures and a scripted Codex substitute. Include history eviction, a moving object crossing another, a missing source mapping, a linked file, and a project text field that tries to widen the edit. Verify the original project, recording and live session remain protected.

**Boundary checks.** Run these with disposable projects and synthetic data.

- Reject absolute, parent-relative and linked source references without reading outside authorized roots. A changed source digest prevents attachment. Treat an untrusted handoff from another project the same way.
- Put unique markers in a credential, battery save, session invitation, omitted input, previous conversation and cancelled result. Inspect test requests, subsequent conversation context, logs and export artifacts. No excluded marker may appear.
- Have a test build and its child attempt to read a dummy credential, connect to a local test listener, open a mock device and write outside the preview workspace. Verify denials, no connection, unchanged sentinel files and an untouched original project. When isolation is unavailable, no build process starts.
- With only observer access, attempts to pause, inject input, change memory, retrieve saves or take control must have no effect. Compare the continuing session with the same input sequence without an observer.

**Native checks.** Start with a clean macOS profile and no shell configuration. Exercise missing-tool recovery, then open two projects with Codex disconnected. Verify Finder launch, focus, accessible labels, save and undo. At two window sizes and 1× and 2× backing scales, check both inside corners of the door, adjacent pixels, the bezel and overlapping targets. Keyboard selection must expose the same choices in a stable order. Pick the paused door and use **Open in RGB Studio**. Verify the matching project, selected door, inspector and captured picture. Both projects retain their drafts and Pocket remains paused.

**Live checks.** Run the two unlabeled door questions and a scoped move with real Codex in an authorized test environment. Score evidence and observed changes independently of answer phrasing. Report scripted and live results separately. An unavailable live session leaves that check pending.

Keep a result per requirement with fixture version, build identities, checks run, observed outcome and links to approved evidence. Use the project's [status conventions](../../COMPATIBILITY.md) and [publication rules](../../PUBLICATION.md). Keep emulator and device claims separate. Follow [licensing rules](../../LICENSING.md) for dependencies and assets.

## Decisions for review

- **Project support.** Start with the inspected Pressure Plate pair, relay and single-room projects. Use a separate guard-and-chest example for R10 and a crowd fixture for R12. The current [relay format](../../../tools/rom/src/studio.rs) allows eight objects per room and a fixed set of fields. These examples avoid changing that contract. The on-disk representation for additional authoring settings remains open. R10 and R11 require those settings to survive reopening.
- **Apply and save.** This draft proposes that Apply updates the open documents and ⌘S saves them to disk. A preview is optional for an otherwise valid edit. Show which revision was actually tested.
- **Integration.** The accepted intent suggests Codex App Server. The transport and isolation mechanism remain open. Manual authoring, local inspection, validation, review of an existing proposal, Apply and Undo remain available offline. If Codex is unreachable, show that a new answer is unavailable and retain the unsent draft locally. Never send it automatically on reconnect. The [Pocket specification](../rgb-pocket/SPEC.md) and existing replay checks remain in force.

Visual scripting, a cinematic timeline, general-purpose physics, GameMaker import, a new scripting language and cartridge programming are outside this scope.

## Provenance

Based on the [accepted intent](INTENT.md) at `2d97c86e20f2d5588c9f09e0272113bc16f09ee0`, SHA-256 `2e849e77dcaba5d78243872ff4e8d39e4ac637b0f38584897789c41f711df8af`. This draft records proposed requirements. It does not establish acceptance or implementation of Studio.
