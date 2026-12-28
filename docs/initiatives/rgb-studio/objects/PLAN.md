# Reusable objects in RGB Studio

| Review | Details |
| --- | --- |
| Status | Draft for review |
| Author | Codex |
| Created and updated | 2026-12-28 UTC · collapsible sections and nested folders |
| Accepted by | Pending |
| Accepted on | Pending |
| Source | Standalone request for reusable player, mob and item objects in the left sidebar, followed by the owner’s GB Studio Game World reference and [documentation](https://www.gbstudio.dev/docs/). The owner requested independent collapse controls and folders for Rooms, Objects, Sprites, Code and Variables, the label Code and support for sprite sheets. |
| Baseline | `26b316b` · [Planning record](../../../journal/OBJ00/PROGRESS.md) |

**Create a Power Cell once, drop it into two rooms and edit both from the sidebar.** The author can still give the cell in Intake its own message. The library belongs to the game. An **object** defines what something is and how it behaves. An **instance** records where it appears and what is different there.

**Recommended order** — Prove reusing a pickup in two rooms first. Add player and mob controls, then the connected world, event and variable views. Finish with Pocket handoff and a safe path for existing games. The first release keeps gameplay in Rust.

Use the [GameMaker object and instance model](https://manual.gamemaker.io/lts/en/Quick_Start_Guide/Objects_And_Instances.htm) and [per-instance properties](https://manual.gamemaker.io/lts/en/The_Asset_Editors/Object_Properties/Object_Variables.htm) as interaction references. This extends the [Studio intent](../INTENT.md) and [R5, R6 and R10](../SPEC.md). The proposed starter and file format are new decisions for review. The accepted [Studio plan](../PLAN.md) and [Rust rules plan](../../rgb-dsl/PLAN.md) stay unchanged.

## The first five minutes

1. In **New Game → Objects**, expand **Objects → Items** in the left sidebar and choose **+ → Pickup**. Name it **Power Cell**, select **Sprites → Pickups → Cell** for its two tile states, choose lamp 1 as its reward and enter `POWER CELL` as the message. The new row has zero uses.
2. Drag it onto an open tile in Dock. Switch to Intake and place another using **Place in Room**, arrow keys and Space. The row now shows two uses. Press Escape to cancel placement. Selecting a row alone never changes the map.
3. Click the Intake cell and override its message with `BACKUP CELL`. Choose **Edit Object**, change the shared message to `CELL FOUND` and review **1 instance changes · 1 keeps its override**. Dock changes. Intake retains its message.
4. Save, reopen and press A on each item in play. Verify the two messages. Choose **Reset Field** in Intake and see both use `CELL FOUND`. Undo restores the override. Moving or removing either placement leaves the other alone.

## Start with an object or with something already in a room

GB Studio’s [prefabs](https://www.gbstudio.dev/docs/project-editor/prefabs/) add a useful workflow to the GameMaker model. An author can discover something worth reusing **after** building it. Keep a single **Objects** library and make the following actions available from the inspector.

| Action | Effect |
| --- | --- |
| **New Object from Instance** | Use the selected instance’s effective shared fields as defaults for a new named object. Keep the instance ID, position and local destination. Link it to the new object and clear the overrides that became defaults. For an already linked instance label this **Make Unique**. Its previous siblings retain their object. |
| **Apply to Object…** | Pick one field or the supported changes in an event. Show the new defaults, inheriting uses and skipped overrides. On confirmation promote those values and clear just those overrides on the source instance in one undo step. Never promote location, destination, unrelated fields or Rust code. |
| **Reset Field / Reset Event** | Remove only that local override or the overrides belonging to that event. Show the effective values before applying. Every other placement stays untouched. |

Make Unique gives the selected placement independent defaults. Art and Rust references remain shared and the inspector lists their uses. This achieves the useful part of unpacking while keeping every ordinary placement linked. For v2 projects the copy workflow below is the entry point.

## Folders in Rooms, Objects, Sprites, Code and Variables

Ship **nested folders in Rooms, Objects, Sprites, Code and Variables** with the first playable library. Use one native outline with an independent tree per section. Keep small collections flat and support hundreds of objects. The starter exposes eight lamp flags in Variables.

**Collapse a section.** Give each of the five headers a disclosure triangle. Click the title or triangle to hide or show that section’s rows. Any combination can stay open, including none. Keep its name, count and available add buttons visible. Add buttons act independently. After creation, expand the destination and reveal the new item. Keep Search, Dialogue Review and Cartridge accessible even with all five sections closed.

Keep the canvas and inspector on the current selection when its section closes. Restore open subfolders and the section’s scroll position when it reopens. With a header focused, Left collapses, Right expands and Space or Return toggles. Keep focus on the header and expose its expanded state to VoiceOver. Skip hidden rows during keyboard navigation.

| Section | Example path | What moves together |
| --- | --- | --- |
| Rooms | Station → Intake | A room keeps its instances, start and connections. |
| Objects | Items → Power Cell | A definition keeps its placements and overrides. |
| Sprites | Pickups → Cell | A sheet carries its named sprites by default. Move Cell independently and it still uses cells 7–8 of Station.png. **Return to Sheet** restores its place under the sheet. |
| Code | Interactions → interaction | A Rust file carries its verified handlers by default. Move interaction independently and it still opens `rules::interaction` in `src/rules.rs`. **Return to File** restores its place under the file. |
| Variables | Power → Auxiliary Power | Move a flag by itself or with its folder. Lamp 1 stays bound to bit 0. The pickup that grants it and the door that requires it keep using the same flag. |

Show each entry once. Filing a sprite or handler separately changes only where it appears in the outline. Its inspector still links to its sheet or file. Frames and callers remain navigational links. Moving a sheet or file leaves separately filed children in place.

- **Organize.** Create an empty folder at the root or inside another folder. Create supported items directly in the selected folder. In Variables the folder button organizes existing flags. It never allocates another bit. Rename inline. Drag one or several items or an entire folder, or choose **Move to…** from the keyboard. Offer the section root as a destination. Prevent cycles, duplicate sibling folder names and moves across sections. **Remove Folder** moves children to the parent and preserves all content. Resolve name conflicts before changing anything. Each action has one undo step.
- **Find.** Search names, roles, folder paths, sheet names, source paths, symbols, variable labels and lamp numbers across collapsed sections and folders. Temporarily show matching sections without changing the saved layout. Show the sidebar path and original sheet or file for each match. Distinguish definitions from room instances. Clearing search restores the previous section, folder and scroll states. Offer **Reveal in Rooms**, **Reveal in Objects**, **Reveal in Sprites**, **Reveal in Code** and **Reveal in Variables** from linked selections. An explicit reveal opens only the target section and its ancestor folders, leaving unrelated sections as they were. Use arrow keys to navigate and expand branches, Return to open and Escape to clear search.
- **Keep counts meaningful.** Count each room, definition, sheet, named sprite, file, verified handler or variable once under its visible folder, including unused entries. Exclude instances, frames, callers and variable reads or writes from folder totals. A definition shows its placement count and a sprite shows its frame count. Keep these distinct from the eight slots available in a room. Use a lazy outline with a per-draft index for paths and usages so search and expansion need no per-row helper calls.
- **Keep play unchanged.** A folder move never renames a game entity, moves a file or changes a room's entry point, save ID, door links, build order or position on the World canvas. Moving a room card leaves its folder intact. Dropping an object onto a room canvas places an instance. Moving it inside the outline only changes organization.

## One selection across the world, room and inspector

The most useful idea in the GB Studio reference is seeing **where an object lives, what it does and what it connects to** at the same time. Use RGB's existing term **Room** for a scene. Keep a single window. World and Room are two zoom levels of the same project.

```text
PROJECT               WORLD  /  ROOM                   INSPECTOR
  Search project      Dock               2 / 8 slots   Power Cell · Instance
▾ Rooms           +   ┌────────────────────────┐       Intake   X 6   Y 9
  ▸ Harbor        1   │ P ◆                Door├──┐    Edit Object · 2 uses
  ▾ Station       1   └────────────────────────┘  │
    ▾ Intake                                      │    Sprite     Pickups › Cell
        Power Cell    Intake             3 / 8 slots   Reward     Lamp 1  Inherited
        Sentry        ┌────────────────────────┐  │
▾ Objects         +   │ P ◆      S ┄ ┄         │  │    Interact
  ▸ Characters    1   │ ↑                      │  │      Grant Lamp 1
  ▸ Mobs          1   │ └──────────────────────┼──┘      Display BACKUP CELL
  ▾ Items         1   └────────────────────────┘         Override · Reset
      Power Cell  2
  ▸ Doors         1   Links   Collision   Fit          Open Code   Show Uses
▾ Sprites         +
  ▸ Artwork       3
  ▾ Pickups       1
      Cell        2
▾ Code            +
  ▸ Gameplay      2
  ▾ Interactions  1
      ƒ interaction
▾ Variables       +
  ▾ Power         2
      Auxiliary Power
      Backup Power
  ▸ Other lamps   6
  Dialogue Review
  Cartridge
```

This small example shows one definition under Items and two uses of Power Cell. The Player definition counts room starts. The room counter excludes the player. Artwork contains Station.png, Walk and Sentry. Cell has two frames from that same sheet. Selecting an object highlights all its uses. Selecting a room child or an actor on the map picks exactly one placement. **Show Uses** and Back preserve the author's location.

| Bring over from the screenshot | RGB behavior |
| --- | --- |
| [Grouped navigation](https://www.gbstudio.dev/docs/project-editor/navigator/) and search | Expand rooms to see their instances. Search rooms, objects, sheets, sprites, code and variables by name. Show folder paths in results. Group Rust files, functions and their callers under **Code**. Keep **Dialogue Review** separate. |
| [Connected rooms](https://www.gbstudio.dev/docs/project-editor/scenes/) | Pan, zoom, fit and open any room. Click empty space to inspect project settings. Mark the starting room separately from each room’s entry point. Draw directed links from doors to destination starts. Choose a link to inspect its source door, gate and destination. Show selected links first in dense worlds. Offer the same destinations as a keyboard list. Moving a room card arranges the view. **Change Destination** edits gameplay separately. |
| Room tools and [limits](https://www.gbstudio.dev/docs/project-editor/scenes/limits/) | Add Place and Erase alongside Select and Paint. Erase previews the affected layer and placement. Toggle collision, patrol bounds, starts and links. Show occupied slots out of eight on each thumbnail. Keep measured sprite peaks in [Cartridge](../../../../apps/RGBStudio/RGBStudio/Budget.swift) with their run and frame. A pickup drawn as a tile occupies a slot without consuming a hardware sprite. |
| [Actor inspector](https://www.gbstudio.dev/docs/project-editor/actors/) | Edit tile X/Y alongside a [sprite preview](https://www.gbstudio.dev/docs/assets/sprites/) with dimensions, frames and art uses. Show movement and animation timing separately. Describe the actual collision response. Pin a selection for comparison. Offer facing, collision groups or screen-fixed actors only when a template implements and tests them. |
| [Event tabs](https://www.gbstudio.dev/docs/scripting/) and dialogue | Show applicable Create, Update, Interact and Collision tabs. For a supported interaction show the requirement, success action, dialogue pages, sound and locked branch in play order. Preview the 32-character pages and game font. Each editable field shows its scope. Custom Rust gets a source link and an unknown behavior label when an accurate summary is unavailable. |
| [Dialogue Review](https://www.gbstudio.dev/docs/project-editor/) | Search messages across rooms. Show a shared success or locked message once, list its uses and show each local override separately. Jump to the right field in the inspector. Show both authored text and expanded cartridge page cost. |
| [Code](https://www.gbstudio.dev/docs/scripting/custom-scripts/) and [Variables](https://www.gbstudio.dev/docs/scripting/script-glossary/variables/) | List verified Rust handlers and callers. Give the eight lamp bits readable labels and link to known readers and writers. For example, follow a pickup grant to a door that requires it. A door's forbidden mask is a read. A switch toggles a bit. A pickup grants it. Distinguish a captured value from the authored condition. |
| [Debugging](https://www.gbstudio.dev/docs/debugger/) in context | Link build errors and test failures to the affected room and instance. Keep Play & Inspect in Pocket. Return with the selected frame and observed values beside the authoring fields. Let authors watch a published flag across recorded frames. Mark missing samples. Keep this view read-only. |

**Second demonstration.** Select the Dock door on the world map and require Lamp 1. Name the flag **Auxiliary Power**. Choose **Reveal in Variables** on the door requirement. Follow **Variables → Power → Auxiliary Power** to the Dock cell that grants it. In play the door denies entry before collection and opens after the cell grants power. Enter Intake, inspect the second cell's local message and return from Pocket to that instance. Changing the flag's display name must leave both masks untouched.

## How the editor should feel

- **Browse.** In [Workspace.swift](../../../../apps/RGBStudio/RGBStudio/Workspace.swift) order the main groups **Rooms → Objects → Sprites → Code → Variables**. Keep Cartridge accessible. Filter by name or role. A click selects the definition in the inspector while keeping the canvas visible. Double-click or Return opens its editor in the center. Back returns to the same room, zoom and selection. Show thumbnails and accessible names.
- **Create and organize.** Offer New, Rename, Duplicate and Delete from the keyboard and context menu. Duplicate gives an object independent defaults and no uses. It retains links to the same artwork and Rust handlers. Show their full usage before editing either. Block deleting a used definition and link to its uses. Duplicating a room instance instead places a new use of the same object with its own copy of the local overrides. Keep each operation in one undo group.
- **Place.** Preview the sprite, occupied cells and patrol path under the cursor. Reject walls, occupied cells, locked layers, invalid paths and a ninth placement with a reason at the affected cell. Use the same validation for pointer, keyboard and proposed edits. Repeat placement only while Place is active. Show a distinct player start marker.
- **Edit.** Keep **This Instance** and **Edit Object** visibly distinct. Position always belongs to the placement. Show each field's source and a per-field reset. For multi-selection expose common fields, mark mixed values, allow pinning for comparison and write only touched fields. Preview affected rooms, skipped overrides and any wider art or Rust scope before applying shared changes.
- **Follow behavior.** Show only events the template provides, with links to their Rust handlers, callers and uses. A pickup can open the shared interaction rule. A sentry can open movement and collision. A missing or ambiguous handler gets an explanation. Opening a game runs no project code. All manual work functions offline.

## Sprites and sprite sheets

Keep the existing [Sprites section](../../../../apps/RGBStudio/RGBStudio/Project.swift) and [pixel editor](../../../../apps/RGBStudio/RGBStudio/Canvas.swift). Add a searchable library above the frame level. A **sheet** groups artwork from one image. A **sprite** names an ordered selection of cells on that sheet. An **object** chooses a compatible sprite and supplies the behavior. Two objects may look identical and grant different rewards. A sprite row opens its art. Only an object can be placed in a room.

1. **Sprites → + → Import PNG Sheet…** accepts a strip or a multirow grid. Show the image dimensions, numbered 8×8 cells and RGB's four-shade preview. Support a single frame too. Use [GB Studio’s frame and animation workflow](https://www.gbstudio.dev/docs/assets/sprites/) as inspiration. Start with RGB's native cell size. Defer composite actors and arbitrary frame sizes.
2. **Select and name.** Pick cells in order by mouse or keyboard. Scrub, reorder and preview before committing. For a 32×16 sheet called **Station**, select the top row as **Walk**, then the two lower pairs as **Sentry** and **Cell**. Label the pickup states **Unlit** and **Lit**. Show a state toggle for the pickup and playback with timing for a walk. The starter includes these sprites so making the first object never requires an external image.
3. **Assign.** In the object inspector pick **Sprite → Pickups → Cell** with a thumbnail, both states and the source sheet Station.png. **Edit Sprite** reveals the same selection in Sprites. **Show Uses** lists every referencing definition and its room placements. Reassigning a definition changes its appearance across its instances. Editing shared pixels affects every consumer, including terrain. Show this scope before applying. Offer **Make Sprite Unique** only when a compatible free range exists.
4. **Reimport…** lets the author pick a new PNG explicitly. Match by saved cell coordinates and preserve sprite IDs, frame order and object bindings. Show changed frames, local pixel edits at risk and affected uses. Require remapping if the grid changes. Cancel leaves the draft intact. Each accepted import, reimport or reassignment is a single undoable edit saved with the rest of the draft.

**Runtime mapping.** Keep the existing 72 art tiles. Pack chosen cells in the requested order into a compatible range. For a pickup, reserve two consecutive tiles within 0–31, such as 12–13. The player uses 1–4 frames at 32–35 with 1–32 ticks per frame. Sentries share 36–37 with the existing animation cadence. Patrol speed is independent. Show the destination, any sharing and remaining compatible space before applying. Protect terrain, font, interface and reserved art using the starter's declared layout and actual uses. Never infer free space from a blank tile. Reject incompatible counts or exhausted ranges with an explanation. Distinct graphics per sentry would need a runtime change.

**Import boundary.** Send bounded bytes to the author helper. Check PNG size, static format, dimensions, cell alignment and decoded memory limits before allocating the pixel grid. Reuse [the bounded opaque PNG reader](../../../../tools/rom/src/lib.rs) and [the compiler’s shade conversion](../../../../tools/rom/src/assets.rs). For the first release reject non-opaque input with instructions to flatten it. Preview shade zero as transparent on hardware sprites and as a visible shade on background tiles. Keep importing separate from building. Retain selected cells only, with unused cells shown as empty in the saved grid. Reopen the source PNG explicitly to add more cells. Builds and existing selections must work without it.

## What each object can do

| Role | Shared definition | Instance and play behavior |
| --- | --- | --- |
| [Player](https://www.gbstudio.dev/docs/project-editor/player/) | One required definition the author can name, with walk frames 32–35, frame count, timing and links to Rust input and movement. | Start in the first room on a fresh game. One entry point per room. Dropping Player moves that start, with a preview of the old and new positions. A start uses no ordinary slot. A saved position still wins on restore. Prevent duplicate players and missing starts. |
| Mob · Sentry | Choose the patrol behavior, inspect or edit shared frames 36–37 and set a default step interval of 8, 16 or 32 game ticks in the new starter. | Each sentry has its own origin and optional interval override. Draw and collision use the same position calculation. Preview the two required clear cells to its right. |
| Item · Pickup | Choose a consecutive unlit/lit tile pair, required lamps, reward lamps and success/locked messages. | Stand on the tile and press A, matching RGB’s existing interaction rule. Allow field overrides. The starter grants lamp bits. Two cells that grant the same bit share that progress. Show this in the inspector and let the author choose a different bit for independent rewards. |
| Door, switch, NPC, beacon | Expose existing typed fields and [Rust rules](../../../../examples/pressure-plate-rom/templates/relay-rules/src/rules.rs) as supported by the template. | Keep local destinations and room-specific exceptions. Check gates against both drawing and interaction. |

The first release offers named objects built from supported behaviors. A designer can create many different pickups and sentries. New mechanics stay in ordinary Rust. A new handler needs a declared template binding before Studio can expose its fields. The current rules support one state change per branch with optional text and sound.

**Next runtime candidate.** GB Studio’s [triggers](https://www.gbstudio.dev/docs/project-editor/triggers/) suggest reusable invisible areas for doors or encounter zones. Model a rectangle with Enter and Leave events as a future object behavior. RGB’s existing single-cell switch requires interaction in Relay. Before adding an area tool, specify edge transitions, overlap order, spawn inside a region, room changes, reset and storage cost. Prove one entry, no repeats while standing still and one exit. Leave screen pinning, new collision groups, arbitrary event sequences, new save types, dynamic spawning and object inheritance for separate decisions.

## Storage and compatibility

**Proposed decision for review** — Introduce an opt-in `objects` starter based on `relay-rules` using version 3 of `assets/studio.json`. Keep the existing default starter. This version belongs to the world document. Keep the project marker and cartridge save format unchanged. Version any inspection changes separately.

The current [compiler](../../../../tools/rom/src/studio.rs) checks exact fields. Extra definitions already fail validation in v2. [Build staging](../../../../apps/RGBStudio/RGBStudio/BuildInputs.swift) excludes editor settings. Keeping definitions and placements in one authored document lets CLI builds, Studio drafts, undo and recovery operate on the same input.

| Authored record | Contract |
| --- | --- |
| Sheet and sprite | Store stable IDs and names in v3. A sheet records its grid dimensions. Each sprite records its sheet ID, role, ordered source cells and assigned tile range. Keep normalized pixels once in the existing art array. The source PNG stays external. Store no absolute path. Validate references and prevent deletion of used art. |
| Object | Permanent project-local ID, unique display name, supported behavior, sprite ID and typed defaults. The template maps behaviors to Rust symbols and declares allowed overrides, ranges and required fields. |
| Instance | Permanent project-local ID, object ID, tile coordinates and sparse overrides. Absence means inherit. An explicit value equal to today's default remains pinned until reset. |
| Room | Keep the stable room ID, ordered placements, terrain and player spawn. A spawn refers to the sole player through the world. Store door destinations by room ID and resolve them for the compiler. Keep room save IDs and their retirement rules separate from object and instance IDs. |

**Editor-only data.** Extend [the existing settings](../../../../apps/RGBStudio/RGBStudio/Layers.swift) with a versioned, backward-compatible section for room layout, folders and optional flag labels keyed by stable IDs or bit positions. Preserve brushes and locks. Use deterministic layout and default labels without the file. Remember section and folder expansion plus scroll positions locally per user and project. Open all five sections on first use. Keep zoom, search and selection local too. Collapsing a section never changes project files, marks the draft dirty or adds an undo step. Layout changes participate in undo and Save. They leave the build inputs unchanged.

**Folder storage.** In `.rgb-studio/settings.json`, give each folder an ID, section, label and optional parent ID. Key membership by section, item type and identity. Use permanent room, object, sheet and sprite IDs. Key each lamp variable by its fixed bit in `game.power` (0–7). The display name, folder and row order can all change independently. An explicit destination is a folder in that section or its root. Without a destination a sprite follows its sheet, a handler follows its file and other entries appear at the root. Returning to a source clears the explicit destination. Folder labels are independent of authored names. Keep every live entry reachable once if membership is stale or corrupt. Report the problem and never overwrite unreadable or newer settings.

**Code identities.** Match file membership only against project-relative paths already in [Project.rust](../../../../apps/RGBStudio/RGBStudio/Project.swift). Folder metadata cannot authorize file access. Pair the file path with the qualified [rule symbol](../../../../apps/RGBStudio/RGBStudio/Rules.swift) for an independently filed handler. Recheck its unique anchor against the current draft. Keep plain text matches for `fn` searchable under their file. Report missing or ambiguous links after an external edit and never guess a replacement by basename or line number. Organizing Code must preserve unsaved edits, source paths, Rust modules and Pocket jumps.

Allocate opaque IDs once. Rename and reorder preserve references. Duplicating or placing creates a fresh ID. Resolve references in a **single Rust implementation** in `tools/rom`. Validate even unused definitions and sprite ranges, then merge defaults and overrides, validate every effective placement and pass the ordered records to the current compiler. Return a host-only map from IDs to room and slot for that revision. Keep display names, definition and instance IDs, inheritance and editor lookup tables off the cartridge. Never edit generated binaries.

Preserve the 128 KiB input bound, 24 banked rooms, eight ten-byte slots per room, page limits and 16 KiB map/dialogue bank. A shared message can occupy several compiled pages. Report the cost after expansion. Reject the entire edit if one affected room fails. Identify the object, instance, room and field. Show the author how to correct it. Use RGB’s actual limits throughout, including 128 expanded dialogue pages for banked worlds.

**Older projects.** Keep current editing and building for v1/v2, Guards, Layers and single-room projects. Offer a usage index where mappings are known. Label those entries as existing kinds or assets. Never infer a shared definition from identical values. Guards relies on four specific slots and [its own speed file](../../../../apps/RGBStudio/RGBStudio/Guards.swift). Keep its specialized controls. Explain how to start an object-capable game when creation is unavailable.

**Adoption path.** After the new starter passes, offer **Enable Objects in a Copy** for recognized v2 relay and relay-rules projects. Preview the file and tool changes. Preserve the original, room IDs, order, custom Rust, art and tests. Give each ordinary placement its own definition initially. Allow explicit grouping with a preview that preserves effective values as overrides. Preserve the existing runtime's fixed patrol and art where applicable. Require compatible bundled build tools and asset parity before offering the copy for play. Defer unrecognized formats. No automatic conversion on open, save or build.

## Implementation order

Each step depends on the previous one. OBJ02 is the first usable library. OBJ04 adds the world overview without delaying that first playable edit. Use isolated task branches, keep evidence in the corresponding `docs/journal/OBJxx/` directory and coordinate the shared data and build contracts with their owners before changing them.

### OBJ01 · Prove the object model can ship on the existing cartridge

The compiler and starter owners agree on the v3 schema, behavior capabilities, ID rules and compatibility fixtures. Implement the resolver alongside [studio.rs](../../../../tools/rom/src/studio.rs). Start with a paired flat and linked two-room world using the same art, open doors between Dock and Intake, player starts and a pickup. Separately freeze the unmodified Beacon Shift route, production assets and disposable saves. Keep the existing compiler path intact for older files. From the first v3 build, block incompatible editors from writing the new format.

**Exit.** Compare `tiles.bin`, `cells.bin` and `objects.bin` byte for byte for equivalent worlds. Prove a rename changes no cartridge data. Test missing references, duplicate IDs, invalid unused defaults, invalid overrides, illegal sprite ranges, blocked spawns, overflow after expansion and room reorder with retired IDs. Keep the last good output on failure.

### OBJ02 · Make the two-room example playable from the sidebar

The tooling owner extends [the author helper](../../../../tools/studio/src/author.rs) with a bounded, versioned query for the resolved view and operations for definitions, placements, overrides and reset. Never save the flattened view. Adapt [the generator](../../../../crates/xtask/src/starter.rs), [New Game](../../../../apps/RGBStudio/RGBStudio/Commands.swift), [native distribution](../../../../tools/native/distribution.txt) and [source packaging](../../../../tools/package-rgb.py) together, including every new compiler module. Ship a fresh, playable two-room starter with (6, 9) free in each room. Give the Power Cell a visible powered frame in this starter. The original Relay tile 13 is blank, which would hide both cells after the first grant. Leave the original tiles unchanged.

The Studio owner adds a shared outline with independently collapsible sections for Rooms, Objects, Sprites, Code and Variables, a sprite and coordinate inspector and dialogue preview under Interact. Start Code with loaded Rust files and existing verified rule links. Show all eight lamp flags in Variables with their labels, lamp numbers and folder controls. OBJ04 adds reader and writer links and expands the handler and caller index. Separate definition, placement and placement-tool selection in [Project.swift](../../../../apps/RGBStudio/RGBStudio/Project.swift). Route [canvas](../../../../apps/RGBStudio/RGBStudio/Canvas.swift) actions and [inspector edits](../../../../apps/RGBStudio/RGBStudio/Authoring.swift) through the helper. Use [ChangeSet](../../../../apps/RGBStudio/RGBStudio/Changes.swift) and [SaveTransaction](../../../../apps/RGBStudio/RGBStudio/Transaction.swift). One gesture or shared change is one undo group. Apply edits to the draft and write only on explicit Save.

Extend the Sprites section with the sheet grid, named selections, usage links, explicit reimport and a compatible sprite picker for pickups. Add a bounded sheet operation to the Rust author helper and keep the legacy single-frame and strip operations available. Bundle Station as normalized starter art. OBJ03 enables assignment and playback checks for the player and sentries.

Seed the example folders in the new starter's settings, including Pickups, Interactions and Power. For Objects projects without settings, initialize neutral defaults in memory as [Project.swift](../../../../apps/RGBStudio/RGBStudio/Project.swift) already does for Layers. Opening or searching creates no files. In a project that began without folders, Undo after the first folder save followed by Save must restore an empty tree. Preserve unrelated keys, brushes and locks. Include simultaneous folder and authored changes in a single save transaction.

**Sprite check.** Import a synthetic multirow PNG and select an out-of-order pair. Share it between two pickup definitions, edit one frame and verify both uses. Reimport with the same grid, then change the grid and cancel. Check undo, reopen, CLI tile bytes and emulator pixels with the source PNG removed. Verify untouched tiles and legacy frame editing. Reject malformed, oversized, animated, translucent or misaligned input, missing cells, occupied ranges and capacity overflow without partial edits.

**Section check.** Expand a nested Objects folder and scroll to a selected item. Collapse Objects and verify the inspector, canvas and other sections stay put. Reopen it and check the folder and scroll position. Close all five sections, search for a hidden item, clear search and confirm the five headers remain closed. Reveal one item from the inspector. Verify only its path opens. Exercise add and cancel from a closed header, keyboard navigation and VoiceOver. Reopen the project and check that a second project has independent preferences. Verify unchanged dirty state, undo history and build inputs.

**Folder check.** Use 120 definitions, including unused entries, and 24 rooms within the 128 KiB input bound. In each of the five sections, search a closed branch, reveal a match and move it with peers. Rename and remove a parent, reject cycles and cross-section drops, then undo, redo, save and reopen. Verify selection follows identity, each item appears exactly once and counts remain correct. Compare `studio.json`, Rust files, world positions, build digest, compiled assets and replay before and after organizational edits. Test missing settings, first-save undo, stale membership and external conflicts.

**Variable check.** Move Auxiliary Power into a nested folder, rename the folder and remove it. Search for both the label and `Lamp 1` while the parent is collapsed. Verify that the same flag stays selected through each move, undo and reopen. All eight flags must appear exactly once, including unused flags. Compare the pickup reward and door requirement masks before and after. In OBJ04 check both links from the relocated flag and in OBJ05 check the same watched bit in Pocket.

**Source links.** File Cell under Pickups and `rules::interaction` under Interactions. Move Station.png and rules.rs elsewhere. Verify Walk and requirement follow their sources while the two separately filed entries stay put. Search by original source, open the correct frames and handler from Power Cell and return to the same instance. Exercise both return actions and an explicit move to the section root. Preserve unsaved edits and bindings through undo and reopen. Test an external rename, an ambiguous handler and an unknown file path in settings. Recheck these jumps from Pocket in OBJ05.

**Exit.** Complete the first five minutes by mouse and keyboard with Codex disconnected. Compare message pixels and reward bits in both rooms after a clean CLI rebuild. Test an explicit override equal to the old default, reset, rename, duplicate, Make Unique preserving the effective values and instance ID, delete protection, undo/redo and reopen. Reject a stale draft, disk conflict and failed save without losing unrelated edits.

### OBJ03 · Support the player, mobs and remaining behaviors

The starter owner maps player animation and starts onto the existing header and room records. In the new starter, extend [the patrol calculation](../../../../examples/pressure-plate-rom/templates/relay/src/game.rs) with a bounded interval. Review the enemy record layout first. A candidate is the enemy-only interpretation of offset 4, with zero retaining the original 16-tick patrol. Preserve byte 9 of slot zero for the save ID. Keep existing games' records and movement unchanged. If the encoding is unsuitable, keep this control disabled and revisit the contract before claiming different patrols work.

The editor owner exposes the remaining roles, typed fields, event links, Apply to Object, Reset Event, mixed selection and pinning. Extend [animation controls](../../../../apps/RGBStudio/RGBStudio/Layers.swift) to the selected Walk sprite. Match preview and play for one and four frames at both timing limits. Replacing the Sentry pair must preview every affected sentry. Use the resolved data for [rule editing](../../../../apps/RGBStudio/RGBStudio/Rules.swift) and [CLI rule checks](../../../../tools/native/src/rules.rs), including mapping a failing slot back to its exact instance.

**Exit.** Promote one instance’s message and check an inheriting second instance and a third with its own override. Undo, save and reopen. A locked or invalid recipient blocks the whole change. Move the start in just one room, restore an existing save and verify the player still works with eight occupied slots. Give one of two sentries an override and change the default. Check movement, drawing and contact on the same ticks, including clock wrap. Verify shared and independent reward bits, incorrect targets, contradictory gates, blocked patrols and the original Guards speed/reset and chest checks. Compare every door's drawing and activation across 256 lamp states with authored and cleared masks.

### OBJ04 · Connect the world map to events and variables

The Studio owner adds the World canvas, shared selection, folder-aware room navigation, link list and editor-only layout. Reuse the resolved room data and existing [layer controls](../../../../apps/RGBStudio/RGBStudio/Layers.swift). Relay uses terrain tiles 1 and 7 for walls. Layers uses a separate two-room mask. Obtain overlays from each template's real collision rules. Index Rust handlers under Code and identify flag reads and writes from declared behavior, with explicit gaps for custom code. Derive Dialogue Review from the same draft. Connect supported event summaries, typed edits and links to the same handlers. Do not execute or rewrite Rust to populate the inspector.

**Exit.** Perform the second demonstration by keyboard as far as play. Verify denial, successful entry, repeated interaction and save/restore. Review a shared two-page message and one override, then verify their page counts and display. Reject unsupported glyphs, empty middle pages, pages over 32 characters and overflow after expansion. Test a one-way link, two doors into the same room, rename, reorder, invalid destination and undo. Exercise 24 rooms and a full eight-slot room. Save and reopen a rearranged world. Compare room order, door targets, save IDs, build input digest, ROM and replay before and after layout, label and overlay changes. Removing editor settings leaves the game playable.

### OBJ05 · Keep shared and local edits distinct across the tools

The Studio and Pocket owners carry the definition and instance IDs through [live selection](../../../../apps/RGBStudio/RGBStudio/LiveBuild.swift) and [StudioKit](../../../../apps/StudioKit/Sources/StudioKit/Selection.swift). Bind a slot to the exact build, room and lifetime. Today's inspection publishes only two moving sentries per room. Mark additional moving targets unavailable until their positions can be verified. Offer **This Instance**, **Object Defaults**, **Shared Art** and **Shared Rust** as separate proposal scopes. Recheck revision, dependencies, permissions, locks and actual affected fields on Apply. Keep questions read-only.

**Exit.** Complete the second demonstration through Pocket. Pause on the Intake cell, return to its instance, open the definition and jump to Dock. Repeat after reorder, deletion, slot reuse and a stale build. A missing mapping cannot select a replacement. Check the flag watch against a captured power change and a history gap. Use a scripted proposal to test a changed selection, a hidden extra edit, a locked recipient and a missing handler. No partial writes or unexpected scope expansion.

### OBJ06 · Verify adoption and distribution

The compatibility owner implements the copy workflow and checks [the native browser editor](../../../../tools/native/src/studio.rs) and [legacy workbench](../../../../tools/workbench.py). Reject unsupported v3 writes on the server before they can flatten data. Preserve v1/v2 editing. Test mixed tool versions and show the required upgrade. Add installed examples to [Studio scenarios](../../../../tools/studio/scenarios.py) and [native tests](../../../../apps/RGBStudio/Tests/StudioTests.swift).

**Exit.** From a clean install create, edit, save, reopen, build, inspect, test and export an Objects game. Convert disposable copies of both relay starters, compare assets, old saves and routes, then deliberately fail conversion and verify the original hashes. Recheck Guards, Layers and single-room editing. Compare production ROM size, static RAM, bank use, sampled sprite peaks and frame timing with the baseline. Preserve existing budgets. Withhold the new starter from distribution if a gate fails and retain build support for created projects.

## Verification for implementation

Run from the repository root with the pinned tools and warmed caches. The second block assumes a compatible installed CLI, target kit, Mac and PyBoy. The proposed starter becomes available in OBJ02 and its rule checks in OBJ03.

```sh
set -eu
for project in tools/rom tools/studio tools/native
do
    (
        cd "$project"
        cargo fmt --check
        cargo clippy --all-targets --locked --offline -- -D warnings
        cargo test --locked --offline
    )
done
cargo xtask verify-studio
```

```sh
set -eu
rgb=$(command -v rgb)
RGB_STUDIO_TARGET_CLI="$rgb" cargo xtask verify-studio
work=$(mktemp -d)
"$rgb" new --template objects --name cells "$work/cells"
cd "$work/cells"
"$rgb" build
"$rgb" test --compare
"$rgb" test --rules
"$rgb" stats --scenario tests/smoke.json --json
"$rgb" export
```

Retain the input fixtures, exact source changes, build identities, asset comparisons and replay results. Require independent review and the applicable Foundation, Native RGB and RGB Pocket CI checks before integration. Distinguish local, emulator, optional live and hardware results. This draft authorizes no implementation, integration, publication or hardware work.
