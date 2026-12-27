# RGB Studio — edit a game visually, in Rust, or with Codex

| Review | Details |
| --- | --- |
| Status | accepted |
| Author | Codex |
| Created and updated | 2026-12-27 UTC |
| Accepted by | Martin Englund |
| Accepted on | 2026-12-27 UTC |

## Why we want this

Build RGB Studio as a **native macOS app written in Swift**. Use it to create and edit Rust games, then play and inspect them in RGB Pocket.

A game maker steps on a switch. The door still looks closed. They pause **RGB Pocket**, click the door and ask Codex, **“Why are the bars still there?”** They can follow the answer straight to the Rust that draws the door, try a fix and watch the same moment again.

Picking an object in play or in the level editor should lead to the same inspector, artwork, behavior and source. The author never has to tell Codex where to find it.

## Pause, select and ask in RGB Pocket

Start with [Pressure Plate](../../../examples/pressure-plate-rom/src/game.rs). In the [recorded Pocket test](../../journal/RP04/PROGRESS.md), both builds first report an open door on frame 16. The player is on the switch at `(7, 9)`. Look at the doorway in the center wall at `(9, 8)`.

| Normal redraw · `door.open = true` | Missed redraw · `door.open = true` |
| --- | --- |
| ![An open passage in the center wall](../../journal/P05/control/on-plate.png) | ![Bars remain across the same passage](../../journal/P05/skipped-redraw/on-plate.png) |

1. **Pause and select.** The player pauses in Pocket or chooses a recent frame from history, then picks an object with the pointer or keyboard. Pocket outlines it and offers a choice when objects overlap.
2. **Inspect.** Show the object's name, room, state on that frame and links to its placement, art and Rust events. Let the player watch a field across recent frames. In the faulty build, the latch changes from closed to open while the bars stay on screen.
3. **Ask Codex.** Type the question in Pocket. Review the picture, object fields, recent inputs, nearby collision data and matching source excerpts before sharing. The answer stays tied to that build, run and completed frame even if play resumes. Separate observations from hypotheses. A useful answer would be “The switch worked. On frame 16 the door reports open, but the picture still shows bars. Check whether the [display code](../../../examples/pressure-plate-rom/src/lib.rs) sent the new door tile to the screen.”
4. **Try a fix.** A question is read-only. If the author requests a change, open the proposal in Studio with the selection intact. On **Try**, run the recorded inputs from equivalent starting conditions in a separate preview. If the inputs or starting state are missing, explain why a comparison is unavailable. Otherwise, compare the first frame reporting an open latch in each build and offer to save the scenario as a regression test. Leave the original session, save and recording alone.

[Pocket already supports pause, history and replay](../../../apps/RGBPocket/README.md). The new capability is connecting a point on the screen to a particular game object and its source. An inspection build needs to identify which objects occupied that area **on that frame**, including moving actors and objects drawn as background tiles. Keep source links on the host and check them against the running build. If a match is missing, ambiguous or stale, offer a question about the visible region and explain what is unknown. Never guess a source target from pixels.

**“Why did this enemy walk through the wall?”** Trace that instance across the available frames. Show its movement, the wall's collision boundary and the relevant Rust handler. If the crucial frames or fields are missing, say what to capture next.

## The Mac editing experience

Launch RGB Studio from Finder and open an existing game folder with **File → Open**. A project sidebar, level or sprite canvas, Rust editor, inspector and Codex panel share a native Mac window. An author can build a room with the mouse or keyboard, jump to the Rust behind a selection and return to the same spot. Standard menus, shortcuts and undo work with or without Codex. No browser or terminal is required.

Choose **Play in RGB Pocket** to build and launch the game. From a paused object, **Open in RGB Studio** brings the matching project window forward with that object selected and the captured frame available for comparison. Preserve unsaved edits in both directions.

Borrow GameMaker's distinction between [objects and instances](https://manual.gamemaker.io/lts/en/Quick_Start_Guide/Objects_And_Instances.htm). Offer these actions wherever they apply in Pocket and Studio.

**Inspect · Edit · Ask Codex · Find usages · Preview · Test · Undo**

| Area | What the author can do |
| --- | --- |
| Project browser | Find a room, tile set, sprite, object or source file. See every use of a shared asset before changing it. |
| [Room layers](https://manual.gamemaker.io/lts/en/The_Asset_Editors/Rooms.htm) | Paint tiles, mark solid ground, connect rooms and place actors and triggers. Hide or lock layers to isolate a patrol, its collision boundaries and the walls around it. |
| [Reusable objects](https://manual.gamemaker.io/lts/en/The_Asset_Editors/Object_Properties/Object_Variables.htm) | Define typed properties and defaults for a sentry, door or pickup. See inherited values, override one placement and reset it to the default. |
| [Events](https://manual.gamemaker.io/lts/en/The_Asset_Editors/Object_Properties/Object_Events.htm) | Select creation, update, collision or interaction on an object. Open the corresponding Rust handler, find its callers or ask Codex about that behavior. |
| [Inspector](https://manual.gamemaker.io/lts/en/IDE_Tools/The_Inspector.htm) | Select several objects. Edit common properties together, see where values differ and pin an item for comparison. |
| Sprite editor | Draw pixels, step through animation frames, adjust timing and preview at Game Boy scale. Use [onion skinning](https://manual.gamemaker.io/lts/en/The_Asset_Editors/Image_Editor.htm) to see faint outlines of neighboring frames. |
| Tile tools | Let [automatic tiling](https://manual.gamemaker.io/lts/en/The_Asset_Editors/Tile_Set_Editors/Auto_Tiles.htm) join walls and corners. Save a group of tiles as a [brush](https://manual.gamemaker.io/lts/en/The_Asset_Editors/Tile_Set_Editors/Brush_Builder.htm) and stamp it into another room. |
| Code and play | Edit Rust beside the level. Build, play and [debug](https://manual.gamemaker.io/lts/en/IDE_Tools/The_Debugger.htm) in Pocket. Return to the selected item from a failed check. |

## What “this one” means

In [Beacon Shift](../../../examples/pressure-plate-rom/templates/relay/README.md), nine rooms have a sentry at `(7, 11)`. All fourteen sentries share two sprite frames and the same Rust patrol rule. Moving one sentry affects one room. Redrawing its eyes affects all fourteen.

**“Move this one a square to the right.”** Selection stays local. **Ask Codex** opens beside the inspector. Before sending, the author sees what Codex will receive, can remove optional context and can narrow what may change. For the Intake sentry, the inspector would show the following scope and preview.

| Intake › Sentry at (7, 11) | This placement only |
| --- | --- |
| May change | The starting column of this sentry in [`assets/studio.json`](../../../examples/pressure-plate-rom/templates/relay/assets/studio.json), at `/rooms/1/objects/4/x` in this revision |
| Included for context | Nearby tiles, occupied cells, spawn and the rule that two cells to the right must be clear |
| Shared, read only | Sprite frames 36 and 37 and [`Room::drone`](../../../examples/pressure-plate-rom/templates/relay/src/game.rs), used by all fourteen sentries |
| Proposed result | Column 7 → 8. Highlight the old patrol from 7 to 9 and the new patrol from 8 to 10 on row 11. |

Clicking elsewhere leaves the request attached to Intake. The array index identifies a sentry only within the selected project, source revision and unsaved draft. If the objects are reordered, Studio should ask for a fresh selection.

**“Make just this sentry blink”** needs a different answer. Codex should explain the shared frames and offer to change art and Rust together. The author can approve that wider scope without repeating the request. Studio then presents one proposal listing every affected file and placement. Declining leaves the shared sprite untouched.

To change the rule itself, open `Room::drone` and ask **“Make all sentries patrol at half speed.”** Show the affected rooms and Rust diff. The author can revise the code by hand before trying it.

**“Have these three guards protect this chest. Unlock it and play a sound when all three are defeated.”** Select the guards and chest together. Show which objects play each role and which events connect them. A nearby guard outside the selection stays independent. If the game lacks a defeat event or a sound, make that dependency visible before widening the edit.

## Design within the cartridge budget

Show ROM and RAM usage, tile and sprite counts, palette limits and warnings where too many sprites share a scanline. Highlight the affected objects. Include the remaining budget in the context preview so Codex can explain the expected cost of a change. Compare estimates with [build and playback measurements](../../../tools/studio/src/lib.rs) after **Try**. Label static RAM separately from stack use and show which frames were sampled for timing and sprite peaks.

## How we could build it

Build the editor surfaces in SwiftUI and AppKit, following [RGB Pocket’s Mac app](../../../apps/RGBPocket/RGBPocket/Application.swift). Use the [existing browser editor](../../../tools/studio/world.html) as a reference for editing workflows. Reuse the CLI’s Rust tools to load and validate projects, build cartridges and replay tests.

First connect the Pressure Plate door in Pocket to Studio's inspector and prove the read-only question works. Then make the Intake move by hand and through Codex using the same undoable operation. A small editor SDK lets templates describe how a selection maps to source, editable properties, events, references and checks. Extend that model to groups, pixel regions and Rust functions. Where no reliable link exists, let the author select the source by hand. Add automatic tiling, brushes and onion skinning once selection and review work across the editors.

**Share context.** Consider the [Codex App Server](https://developers.openai.com/codex/app-server/) for the conversation. Show the destination, retention policy and exact snapshot before submission. Exclude credentials, saves and private session links. Studio reads the frame locally as a [Pocket observer](../../../pocket/mcp/README.md). Controlling the session requires a separate grant. Keep replay data local unless the author explicitly includes selected inputs. Keep prompts, source, frames and replies out of logs and publications by default. Codex sees only approved context, treats asset text as data and has no direct access to the working project.

**Preview.** Studio checks the proposal against the selected fields, pixels or code and runs the [world validator](../../../tools/rom/src/studio.rs) on world edits. Show the map or pixel comparison alongside the source diff. Only an explicit **Try** runs a preview build, isolated from credentials, the network, devices and writes to the working project. A question alone never runs code or changes files.

**Apply or discard.** Recheck each source file and unsaved draft against the reviewed versions. Reject linked files and paths outside the project. A conflict or failed write preserves the author's work. Apply the entire proposal as one undoable edit or leave it unapplied.

## Scope

Studio edits the same JSON, PNG and Rust files as an external editor. Generated binaries remain build outputs. Preserve existing formats, the [Rust game SDK](../../../crates/rgb-game/src/lib.rs), cartridge constraints and command-line builds. This initiative is separate from the [runtime pilot](../../../INTENT.md). Editing grants no control over a live game or cartridge. Layers and events are authoring tools that must fit the target when compiled. Defer visual scripting, a cinematic timeline and general-purpose physics. GameMaker import and a new scripting language are out of scope.

## How we’ll know it works

**First demonstration.** In the two Pressure Plate builds, pause and pick the door. Ask the same question without naming a file. Codex identifies the missed redraw only in the faulty build and cites the matching frame and latch. Resume while it answers and verify the evidence stays fixed. Open the captured door in Studio and verify the inspector selects it without disturbing unsaved edits. Try the repair separately and confirm the bars disappear when the latch opens. Repeat without inspection metadata and verify that Pocket offers only a region, with no invented object or source link.

**Editing checks**

1. Launch RGB Studio from Finder with Codex off. Open a project, paint a room, edit a sprite frame and change a Rust rule. Save with ⌘S, reopen and play in Pocket without opening a browser or terminal. Check that `rgb dev` plays the same saved changes.
2. Ask Codex to move the Intake sentry. Only its `x` changes. See the shifted patrol in Pocket, check a second room and replay the [route](../../../examples/pressure-plate-rom/templates/relay/tests/route.json) with `rgb test`. Undo restores the old patrol and preserves unrelated work.
3. Decline the wider scope for a blink. No files change. Select frame 36 explicitly and preview an edit across all fourteen placements. Reject it and verify that every pixel is unchanged.
4. Request column 14, where a wall blocks the patrol, or reorder the objects while a proposal is pending. Studio explains the problem, preserves unsaved work and applies nothing.
5. Ask why sentries move together. Verify the explanation points to the shared clock without editing anything. Select the patrol function and request half speed. Verify that each patrol step takes twice as many game ticks and that map and sprite data stay unchanged.
6. In a fresh [single-room project](../../../examples/pressure-plate-rom/templates/authoring.md), select a small patch of the player image and ask Codex to draw a badge there. The same inspector and review flow target `assets/player.png`. Only pixels inside the selection change, and the badge appears in play.
7. Override one guard's speed, change the shared default and verify the override survives. Reset it. Select the three guards and chest, inspect their event handlers and test that the chest unlocks and plays its sound only after the last defeat. A fourth guard has no effect.
8. Stamp a wall brush and check its corners. Lock the collision layer while painting decorations. Use neighboring frames to align a walk cycle. Preview a crowded scene and locate the sprites responsible for a scanline warning.
