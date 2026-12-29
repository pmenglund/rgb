# RGB Studio for macOS

RGB Studio edits local Rust games. RGB Pocket runs them. Keep both applications and the Tools folder together. The [accepted plan](../../docs/initiatives/rgb-studio/PLAN.md) and [rules integration record](../../docs/journal/GE17/PROGRESS.md) describe the development build and remaining checks.

## First session

1. Open RGBStudio.app. Use **New Game From Template** to start from a template or **[New Game From Design](#start-with-a-game-design)** for an existing spec. Choose **Objects** for a reusable object library, **layers** for tile painting and walk cycles, **guards** for linked events or **relay** for the Beacon Shift game. Choose **camera** for a scrolling world. It opens in **Code**. Choose **Sprites** to edit the 16×16 character, preview the walk cycle in either direction, change the frame size and adjust the collision box. Run `rgb edit` in the game directory to paint its four sections or edit individual poses.
2. Pick an item with the pointer or move the focus around a grid with the arrow keys and press Space. In Rooms, choose Paint and drag for a single undoable stroke. In Sprites, draw directly with **Pencil**. **Fill** colors a connected area, **Pick** samples a pixel and returns to Pencil, and **Select** limits drawing to a rectangle. Press Escape to clear it. Each stroke or fill goes straight into the draft and can be undone with ⌘Z. Save with ⌘S. Use **Code** to edit Rust source and choose a function in the inspector.
3. Save with ⌘S, or use **Save & Play** or **Save & Test** to save a draft and run it in one step. Closing offers Save, Discard and Cancel. Use **Play** for the regular preview or **Play & Inspect** for a build with game observations. Only run trusted games. These actions run local project code in a private working copy. The optional Try action has separate isolation requirements.
4. In RGB Pocket, press ⌘P to pause. Click an object or press ⌘J to inspect the frame. When objects overlap, use the Inspect picker to choose between them. **Ask Codex** reviews a question about that exact picture. **Open in RGB Studio** returns to the matching source. Keep the originating Studio window open for authored games. Rebuild after changing source.
5. In Studio, review a proposed change before applying it to the draft. Save explicitly. The author can discard a proposal or undo an applied change. A lock, conflict or missing build can disable an operation.

### Use an object in several rooms

Choose **New Game From Template → Objects**. Select the **Items** folder under **Objects** and use **+ → Pickup**. Name it Power Cell. The starter supplies Cell artwork and grants Lamp 1 by default. Type `POWER CELL` in the success message and press Return. Drag Power Cell to an open tile in Dock, or choose **Place in Room**. Pick Intake from the room menu, move with the arrow keys and press Space. Both rooms have space at (6, 9). Press Escape to return to Select.

Click the Intake cell and set the message to `BACKUP CELL`. Choose **Edit Object**, change the default to `CELL FOUND` and review the affected placements. **Reset Field** restores inheritance. **Apply to Object** promotes the selected exception. **Make Unique** creates independent defaults while sharing artwork and Rust. Save with ⌘S. In play, stand on a cell and press A. Move east to the door and press A to enter the other room. Cells granting the same lamp share progress. Choose a different Grant mask for independent rewards.

* **Navigate** with the five disclosure headers. Search also finds hidden entries. Drag items into a folder in the same section or use **Move to…**. Removing a folder keeps its contents. Labels and room layout are saved to `.rgb-studio/settings.json`. Disclosure state stays on this Mac.
* **Mobs** shades the places an enemy can reach with amber stripes. In **Place**, dots mark valid sentry starts with two free tiles to the right. **Portals** marks exit tiles in cyan. Hover over a tile or use the arrow keys to see the destination and how to enter. These guides are independent of **Collision** and **Starts**.
* **World** shows doors, starts and occupancy. Drag the background to pan. Drag a card to arrange the world. Use **Connections** to select a door and **Change Destination** to change where it leads. **Variables** traces each lamp to its readers and writers. Pick a lamp in Pocket after tracing a frame to see observed changes.
* **Rooms → + → New Room…** starts at 20 × 18 tiles. Enter 3–32 tiles per side, including the outside walls. Smaller rooms use solid padding. The camera follows the player on each axis that exceeds one screen. Maps and dialogue share a 16 KiB bank. The first scrolling room in an unmodified older Objects game also updates its starter code, display library and compiler in the same undo step. Custom runtimes need their own camera support.
* **Sprites → + → New Game Sprite…** allocates an unused 8 × 8 object tile pair. Choose Static to draw both states together or Unlit and lit to draw them separately. Assign the art to a door, pickup, switch, NPC or beacon now or later. All uses of that definition update together. Players and sentries have dedicated frames. Edit their artwork from Objects.
* **Sprites → + → New Drawing…** creates an independent 16 × 16 image by default. Choose multiples of 8 up to 80 × 144 pixels and 40 tiles total. Studio saves drawings in \`assets/studio-sprites.json\`. Choose **Copy Cells to Game Tiles…** to map cells into a game sprite, or **Copy Whole Image to Pose…** for a 16 × 16 drawing in a project with named poses. Check the affected poses and use **Update Copies…** to replace local edits in those destinations later.
* Search for a pose by name or choose it in the canvas. **Mark shared tiles** outlines shared quadrants. Hover or open **Tile details** to see which other poses use each part.
* In Rooms, drag **Erase** over terrain and undo the stroke with ⌘Z. Click a placement to review removing only that actor. Locked rooms offer an explicit unlock action. Projects using the custom wide terrain compiler can open existing 80 × 18 maps. Actor placement on these maps belongs to the game's entry code.
* **Sprites → + → Import PNG Sheet…** reads a static opaque PNG up to 128 KiB, 256 × 256 pixels, aligned to 8 × 8 cells. Use the arrow keys and Space to choose cells in order. A single static cell fills both background states. A pair supplies distinct unlit and lit tiles. The player uses one to four walk frames and every sentry shares one animation. Only selected cells travel with the project. Reopen a PNG to add cells or reimport it. Remap saved cells explicitly when the grid changes.
* **Dialogue Review** counts shared text and expanded pages. Separate pages with `|`. Each page holds up to 32 characters in the game font, with 128 pages after expansion. **Code** links to verified Rust handlers. Review custom logic in its source.
* **Adopt an existing game** with **Enable Objects in a Copy** on compatible banked Relay games. Save the original first. Studio checks the starter’s Cargo manifests and lockfiles, then replaces the copy’s bundled compiler. Projects with custom build controls require manual migration. The copy keeps each placement independent and uses the original fixed patrol. Use **Link to Object** to group compatible instances. Keep Studio and its matching RGB command together. If Studio reports an older command, choose **Game → Configure Tools** and select the accompanying `Tools/bin/rgb`. Older browser editors cannot edit Objects games.

**Guard events.** Select three guards and the chest. Link shows the full proposal before a draft changes. If the starter's defeat handler, notification or chime is missing, review the request for additional Rust scope. The optional repair restores recognized omissions from the installed template. Review customized handlers in the Rust editor.

**Sprite export.** Choose **As Displayed** for an sRGB PNG with the current palette and transparency, or **Indexed Grayscale** for four opaque shades suitable for reimport. **Export PNG…** saves the selected frame at its original dimensions without guides or selections.

### Start with a game design

1. In Codex, use [`$rgb-game-design`](../../skills/rgb-game-design/SKILL.md) to play through the idea and review the first version. The skill saves a short `INTENT.md` and a standalone `SPEC.md`. You can also ask for just the spec.
2. Choose **File → New Game From Design…** (⇧⌘N) and select `SPEC.md`. Review the suggested folder name, template and hardware. You can change each one. If the adjacent `INTENT.md` belongs to the same game, select the option to copy it.
3. Select the **parent** directory and choose **Create Game**. Studio creates a new folder with the selected starter and unchanged copies of the documents. Existing folders are never replaced. The starter is playable. Design details still need implementation.
4. Use **Open in Codex** in the project sidebar to open the saved folder in the desktop app. This action gives the app the project location. It sends no prompt. For example, you could ask “Read SPEC.md and compare it with this starter. Plan a first playable version and the tests for it. Show me the plan before writing code.” Save before switching tools and reopen the project after outside edits.

Studio uses its configured RGB tools for creation. It works without Codex. **Open in Codex** looks for the Codex desktop app in the system or user Applications folder. **Ask Codex** remains a separate action for a selected object or piece of code.

#### SPEC.md format

Start the file with this small YAML header, followed by your Markdown design. Use exactly three plain values indented with two spaces under `rgb:`. Only this leading block supplies settings. Older specs without a header open with manual choices.

```markdown
---
rgb:
  name: windmail
  template: blank
  target: dmg
---
# Windmail

Glide to the postbox in three pushes. A delivery only counts if you stop on it.
```

Use a [valid game name](../../tools/rom/src/identity.rs) and one of `blank`, `relay`, `relay-rules`, `guards`, `layers`, `platformer`, `top-down`, `dungeon`, `objects` or `camera`. Choose `dmg` for Game Boy, `hybrid` for both hardware modes or `cgb` for Game Boy Color only. The target sets the cartridge flag. Color rendering still needs game code.

The importer reads local, unlinked documents up to 1 MiB each. It never runs instructions from Markdown. Settings you override apply to the new project and leave the original recommendation in `SPEC.md` intact.

### Edit a Rust interaction

Choose **New Game From Template → relay-rules**, or open an existing game made from that starter. The regular **relay** starter keeps its original Rust implementation. Studio opens the authored game files without building them.

1. In **Rooms**, choose **Lens** and select the keeper at (13, 9). **Edit This Object** controls the lamps that must be lit, which lamps the keeper grants, and the success and locked dialogue. Use `|` between pages. Select the lift at (17, 9) to see the lamps that must be off and the destination picker. Review the change, apply it to the draft and save. This edits one entry in `assets/studio.json`.
2. Select a door and choose **Open Door Requirement** to jump to `rules::requirement` in `src/rules.rs`. **Rust Rules** and Pocket’s default handoff also open the requirement for a door and the interaction for other rule objects. Explicit source links still open the chosen function. The inspector shows both room IDs for a door. In new games use these IDs to scope a condition to one route. Keep the supplied `gate` in `interaction` so the drawing and the A button use that condition. [Dock example and door tests](../../examples/pressure-plate-rom/templates/relay-rules/rules.md#give-one-route-an-extra-condition)
   Choose **rules::interaction** to edit the action, message and sound. Both functions are shared. **Rule API** gives a short syntax guide.
3. Use **Ask Codex** on the object to choose **This Placement Only**, **Shared Requirement** or **Shared Interaction**. For example, select the keeper and ask for a chime only when it grants lamp six for the first time. Use **Shared Interaction** for this change. Enable **Request a change**, check the attachments and review the diff. For source proposals keep the named function in conventional multiline Rust layout. Edit other layouts directly in Rust.
4. Choose **Test Rules** to check every door against pressing A with all 256 lamp states. Studio offers to save first. A failure identifies the door and shows whether the check used the saved lamp settings or temporarily cleared them. Use **Show Door** to select it in Rooms or **Open Requirement** to edit the Rust condition. On the ordinary relay starter, **Open powered()** opens the door check in `src/interaction.rs`. Save [rule cases](../../examples/pressure-plate-rom/templates/relay/README.md#check-the-intended-behavior) in `tests/rules/expectations.json` to check gates, grants and sound periods. A failed case shows the expected and observed result. Choose **Show Keeper** or **Show Door** and open the relevant requirement or interaction. After changing the game, rerun the check. Run **Test Route** to replay the quest. Check sound in **Play** or use the generated game's `README.md` and `host/` tests to check the Lens chime. Route assertions alone cannot tell you which sound played.
5. With **Play & Inspect**, pause in Pocket and select a keeper, switch, pickup, door or beacon. The inspector shows the placement settings, published power and dialogue, and the two rules from the captured build. **Open in RGB Studio** returns to the originating project, room, placement and source. Build again after an edit to refresh captured evidence.

### Try the door example

Choose **Try Pressure Plate in Pocket** in the welcome window or **Game → Pressure Plate Example**. Head toward the center wall, step onto the switch at (7, 9), pause, and select the doorway at (9, 8). The example deliberately omits one redraw. Compare the door's open flag with the visible bars. The display write link points to the source that produced this build.

Open the door in Studio, create an editable copy and select the display write. Ask for a change to the write count when the latch changes. In the proposal review, **Try → Use Included Example** runs the original input sequence against the candidate. Check the two pictures at the first open latch, timing and crossing before applying. The included replay starts from power on. For a compatible battery-backed recording, place a private copy of the original Pocket save named `initial.sav` in the selected replay folder. It must match both the original cartridge and the recorded initial digest. Only the local replay workers receive the starting bytes. An incompatible save or missing initial state stops the comparison. Stack pointer and sprite samples are shown together only for matching intervals. Saved regression reports describe the comparison and retain its digests. Keep the original recording separately.

### Context and trust

Questions and new proposals are optional. The panel shows the instruction, evidence, change scope and optional attachments. A question cannot apply a change. Remove the image, input history or extra excerpts as needed. **Ask Codex** in both apps uses the existing [Codex sign-in with ChatGPT](https://developers.openai.com/codex/auth/). Sending counts toward your Codex usage. ChatGPT plan, workspace data controls and retention policies apply. The apps never ask for a key and refuse API-key sessions. Manual editing and play work when disconnected.

This development build checks Codex CLI **0.179.0** because it requires an experimental [App Server](https://developers.openai.com/codex/app-server/) isolation feature. Install the CLI at the standard Homebrew location or use a compatible bundled Codex executable. If needed, run `codex login` and sign in with ChatGPT. Choose **Reconnect**. Opening or reconnecting the panel checks the local login and isolation without sending game data. **Disconnect** closes the panel’s connection only. It leaves the shared login intact.

Each **Send** rechecks the account, requests a temporary session with no tools, inherited instructions or project roots, and verifies the response before supplying the reviewed content. An incompatible server stops the request. Review any quoted text, including game comments, before sending. Citations such as [E1] open only matching local source excerpts. Cancellation stops waiting and retains your draft. It cannot recall content already submitted. A retry requires a new Send.

This development pair pins each peer's executable hash. It assumes a trusted local macOS account, application directory, CLI and Docker daemon. It has no Developer ID signature or notarization. Keep private builds, recordings, recovery data and edits in the owner's Application Support folder. Close a Studio project to discard its transient play copies. Do not publish these private folders.

## Recover unsaved edits

Studio keeps a private recovery copy of changes applied to the draft. It updates two seconds after you stop editing, or every thirty seconds during continuous editing. This leaves your project files untouched. Save with ⌘S to write the game. A crash can lose edits made since the last checkpoint, including an unfinished stroke or text still in a dialog.

Reopen the same project folder. **Compare Changes** previews the saved and recovered versions. **Restore Draft** loads the edits as one undoable change. **Discard Draft** removes the recovery copy. Cancel keeps it for later. Saving or deliberately discarding when closing clears the copy.

If project inputs changed outside Studio, **Keep Draft Files Separately** opens a private folder with the recovered files for manual comparison. The current project opens as saved. Studio stores checkpoints under `~/Library/Application Support/RGB Studio/Drafts` and separated files under `Recovered Drafts` alongside it. If **Recovery unavailable** appears, save your work manually.

## Build and verify

Use an Apple silicon Mac with Xcode, the [Pocket prerequisites](../RGBPocket/README.md), the pinned RGB target toolchain and warmed locked Cargo caches. Run commands from the repository root. The destination must be new. The script installs an independent CLI under Tools and leaves the default RGB command and existing applications alone.

```sh
sh tools/studio/build-mac.sh "$HOME/Applications/RGB Studio Development"
sh tools/studio/prepare-examples.sh
cargo xtask verify-studio
```

You can also open the shared RGBStudio scheme in Xcode. Standalone debug apps do not have the release pairing receipts. The example script builds both cartridges locally, verifies the exact inputs and exports the synthetic recordings. It never overwrites differing fixtures.

**Optional isolated Try.** On the trusted development host, use Docker Desktop with the pinned Linux base and the verified Linux SM83 kit. Build the offline image with `sh tools/studio/preview/prepare.sh "$LINUX_SM83_KIT" > "$PRIVATE_IMAGE_FILE"`. Supply that file to Studio when prompted, or set `RGB_STUDIO_IMAGE` to its path when building the pair. A missing or different kit blocks Try. Host Play and Test are separate trusted actions.

**Additional checks.** Set `RGB_STUDIO_TARGET_CLI` to the absolute path of a compatible CLI for compiled scenarios. Set `RGB_STUDIO_DOORS` to the private directory containing Builds and Replays to include door comparisons. Build the comparison binary first with `cargo build --offline --locked --manifest-path pocket/Cargo.toml -p rgb-pocket-ffi --bin studio-compare`. The macOS suite uses a graphical session. CI has no live API calls.

**Additional Mac exercises.** With the paired build, compiled Pocket debug library, private fixtures and cached Mac toolchain archive available, the following commands check the handoff, Play parity and offline setup. The first two open disposable test apps. The setup check uses an empty temporary home and the existing Cargo cache.

```sh
python3 -B tools/studio/check_pair.py "$RGB_STUDIO_DOORS"
python3 -B tools/studio/play_parity.py "$PAIR"
python3 -B tools/studio/play_parity.py "$PAIR" --template relay-rules
python3 -B tools/studio/clean_profile.py "$PAIR" "$MAC_TOOLCHAIN_ARCHIVE"
```

**Attended evaluation.** Run `python3 -B tools/studio/live.py "$PAIR"` to verify local prerequisites. Append `--check-login` to verify your local ChatGPT login and isolation without sending a prompt. Only in an authorized Codex test environment, append `--attended` to open the two examples in random order and a disposable Intake project. An author explicitly reviews and submits each request in the app. An independent scorer records only factual scores. The script checks the exact Intake diff and route.

### Room guides for custom game code

Studio follows placed sentries and doors automatically in Objects projects. If Rust code also controls roaming areas or exits, add a read-only `.rgb-studio/overlays.json` and reopen the game. For example, this room has a mob that can move in a rectangle and a narrow doorway leading to room 1.

```json
{
  "version": 1,
  "mobs": [
    {"room": 0, "name": "Scout", "areas": [[24, 32, 48, 16]]}
  ],
  "portals": [
    {"room": 0, "destination": 1, "rect": [72, 132, 16, 1], "arrival": [9, 2], "action": "Walk south"}
  ]
}
```

Use stable room IDs, independent of build order. Each rectangle gives left, top, width and height in **pixels**, counting from the room's upper left. Multiple rectangles form one mob's range. For walking exits mark the trigger, and for interaction exits mark the object to face. Studio highlights each touched tile and shows the exact trigger within it. Arrival coordinates use **tiles**. World links use these arrivals.

Keep both arrays, using `[]` for an empty group. The optional `sources` object maps project source paths already loaded by Studio to lowercase SHA-256 hashes. Refresh the annotations and hashes after changing those files. Studio warns and skips the custom file if a hash changes, a room or coordinate is invalid, or the file exceeds 64 KiB. Built-in guides remain available. The file has no effect on game logic or collision.

### Game Boy Color artwork

Objects projects with a color profile show the game's palettes in the sprite editor, swatches, sidebar, room and world previews. Each tile stores four indices. On a sprite, the checkerboard swatch at index zero erases a pixel. On a background, all four colors are opaque. Drawing changes the indices in the artwork. To replace a color, click an opaque swatch and choose **Edit Color…**. Pick a preset, adjust red, green and blue, or paste a six-digit hex value. The canvas previews the nearest game color. The picker shows which assets share it. **Use Color** updates that palette across the draft in one undo step. **Cancel** leaves the palette alone. Save to write the palette bank for Play. Sprites have three visible colors plus transparency per palette. Standalone drawings and projects without a game palette use fixed shades.

Put the game's 128-byte palette bank at `assets/colors.bin`. It holds eight background palettes followed by eight sprite palettes, each with four little-endian RGB555 words. Add `.rgb-studio/palettes.json` to tell Studio which palettes the game uses. Reopen the project after changing either input outside Studio. This example assigns background palette 1 to room ID 4, overrides two rows, and gives a four-tile player sprite palette 0.

```json
{
  "version": 1,
  "rooms": {"4": {"base": 1, "rows": {"1": 5, "2": 7}}},
  "objects": {"32": 0, "33": 0, "34": 0, "35": 0}
}
```

Room IDs, row numbers, tile indices and palette numbers start at zero. Room previews follow each row. The sprite editor shows the most common palette for a shared terrain tile in the active room, falling back to another use if necessary. A four-tile pose uses the first tile's sprite palette. Unlisted rooms use background palette 0. With no profile, the standard green shades remain available. If the profile fails validation, Studio warns and uses the standard shades.

For games with decorated rooms, the optional `detailRooms` list gives the stable room IDs in the order of the flattened cell map. Studio reads `assets/detail.json` with 72 tile bank indices in `tiles` and `[cell, brush, graphic]` triples in `details`. It decodes the corresponding graphics from `assets/detail.2bpp` or the editable tile in the current draft. A special graphic appears while its original brush remains in that cell. Gameplay effects, animation and status indicators appear during Play.
