# RGB Studio — edit a game visually, in Rust, or with Codex

| Review | Details |
| --- | --- |
| Status | Draft for review |
| Author | Codex |
| Created and updated | 2026-12-27 UTC |
| Accepted by | Pending |
| Accepted on | Pending |

## Why we want this

A game maker clicks a sentry and asks Codex, **“Move this one a square to the right.”** They see the patrol shift on the map, try walking past it and keep or undo the change. They never have to explain where the sentry lives in the source.

In [Beacon Shift](../../../examples/pressure-plate-rom/templates/relay/README.md), nine rooms have a sentry at `(7, 11)`. All fourteen sentries share two sprite frames and the same Rust patrol rule. Moving a sentry affects one room. Drawing new eyes on its sprite affects all fourteen sentries across nine rooms. Studio should make that difference visible before anything changes.

## What the author sees

Extend the [existing graphical editor](../../../tools/studio/world.html) behind `rgb edit`. A first-time author can build a playable room with the mouse or keyboard. A Rust developer can open the code behind a selection, edit it directly and come back to the same place. Both work on the same project, even with Codex disconnected.

Borrow two ideas from GameMaker. Its [Room Editor](https://manual.gamemaker.io/lts/en/The_Asset_Editors/Rooms.htm) connects the canvas to an inspector, and its [objects and instances](https://manual.gamemaker.io/lts/en/Quick_Start_Guide/Objects_And_Instances.htm) distinguish a reusable definition from one placement. In Studio, that distinction also tells Codex what “this” means.

| Area | What the author can do |
| --- | --- |
| Project browser | Find a room, tile set, sprite, object or source file. See where a shared asset is used. |
| Level canvas | Paint tiles, mark solid ground, place switches and sentries, connect rooms and inspect a patrol in context. |
| Sprite editor | Draw pixels, step through animation frames and preview the result at Game Boy scale. |
| Inspector | Change the selected item's properties, follow its links to shared art or behavior, or choose **Ask Codex**. |
| Code and play | Edit Rust beside the level. Build and play in RGB Pocket, then return to the selection with any errors or failed checks. |

## What “this one” means

Selecting an item stays local. **Ask Codex** opens beside the inspector. Before sending, the author sees what Codex will receive, can remove optional context and can narrow what may change. The move would look like this.

| Intake › Sentry at (7, 11) | This placement only |
| --- | --- |
| May change | The starting column of this sentry in [`assets/studio.json`](../../../examples/pressure-plate-rom/templates/relay/assets/studio.json), at `/rooms/1/objects/4/x` in this revision |
| Included for context | Nearby tiles, occupied cells, spawn and the rule that two cells to the right must be clear |
| Shared, read only | Sprite frames 36 and 37 and [`Room::drone`](../../../examples/pressure-plate-rom/templates/relay/src/game.rs), used by all fourteen sentries |
| Proposed result | Column 7 → 8. Highlight the old patrol from 7 to 9 and the new patrol from 8 to 10 on row 11. |

Clicking elsewhere leaves the request attached to Intake. The array index identifies a sentry only within the selected project, source revision and unsaved draft. If the objects are reordered, Studio should ask for a fresh selection.

**“Make just this sentry blink”** needs a different answer. Codex should explain the shared frames and offer to change art and Rust together. The author can approve that wider scope without repeating the request. Studio then presents one proposal listing every affected file and placement. Declining leaves the shared sprite untouched.

To change the rule itself, open `Room::drone` and ask **“Make all sentries patrol at half speed.”** Show the affected rooms and Rust diff. The author can revise the code by hand before trying it.

## How we could build it

Start with the Intake move. A small editor SDK lets each template describe how a selection maps to source, editable fields, references and checks. Support dragging and undo first. Let Codex propose the same operation. Extend this to pixel regions and selected Rust functions. If Studio cannot trace a behavior, let the author pick the source explicitly.

**Share context.** Consider the [Codex App Server](https://developers.openai.com/codex/app-server/) for the conversation. Show the destination, retention policy and exact snapshot before submission. Exclude credentials, saves and private session links. An author can attach a [Pocket frame](../../../pocket/mcp/README.md) from a matching build. Keep prompts, source, frames and replies out of logs and publications by default. Codex sees only approved context, treats asset text as data and has no direct access to the working project.

**Preview.** Studio checks the proposal against the selected fields, pixels or code and runs the [world validator](../../../tools/rom/src/studio.rs) on world edits. Show the map or pixel comparison alongside the source diff. Only an explicit **Try** runs a preview build, isolated from credentials, the network, devices and writes to the working project. A question alone never runs code or changes files.

**Apply or discard.** Recheck each source file and unsaved draft against the reviewed versions. Reject linked files and paths outside the project. A conflict or failed write preserves the author's work. Apply the entire proposal as one undoable edit or leave it unapplied.

## Scope

Studio edits the same JSON, PNG and Rust files as an external editor. Generated binaries remain build outputs. Preserve existing formats, the [Rust game SDK](../../../crates/rgb-game/src/lib.rs), cartridge constraints and command-line builds. This initiative is separate from the [runtime pilot](../../../INTENT.md). Editing grants no control over a live game or cartridge. GameMaker import and a new scripting language are out of scope.

## How we’ll know it works

1. With Codex off, paint a room, edit a sprite frame and change a Rust rule. Reopen the project and play the saved result through `rgb dev`.
2. Ask Codex to move the Intake sentry. Only its `x` changes. See the shifted patrol in Pocket, check a second room and replay the [route](../../../examples/pressure-plate-rom/templates/relay/tests/route.json) with `rgb test`. Undo restores the old patrol and preserves unrelated work.
3. Decline the wider scope for a blink. No files change. Select frame 36 explicitly and preview an edit across all fourteen placements. Reject it and verify that every pixel is unchanged.
4. Request column 14, where a wall blocks the patrol, or reorder the objects while a proposal is pending. Studio explains the problem, preserves unsaved work and applies nothing.
5. Ask why sentries move together. Verify the explanation points to the shared clock without editing anything. Select the patrol function and request half speed. Verify that each patrol step takes twice as many game ticks and that map and sprite data stay unchanged.
6. In a fresh [single-room project](../../../examples/pressure-plate-rom/templates/authoring.md), select a small patch of the player image and ask Codex to draw a badge there. The same inspector and review flow target `assets/player.png`. Only pixels inside the selection change, and the badge appears in play.
