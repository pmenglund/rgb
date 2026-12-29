# Crossroads

Run `rgb play` and hold the D-pad to walk. Try a diagonal, then follow a road to the end. The map slides under your character until the camera reaches an edge. You can keep walking to the trees.

## Make your own map

Run `rgb edit` to paint the four 20×18 sections. Try planting a tree in the grass near a road. Save, then run `rgb play` and walk into it. Trees (tile 1) and water (tile 7) block movement as soon as the player's collision box touches them. Walking diagonally into a wall lets you slide along it.

`assets/world.json` lists the sections in reading order. Keep all four entries. The first two form the top row, the last two the bottom row.

| West | East |
| --- | --- |
| grove (northwest) | pond (northeast) |
| meadow (southwest) | orchard (southeast) |

The `landscape` function in `src/game.rs` joins the sections at build time. It paints two roads over the shared borders, leaving the outside rim intact. Change that function to move the roads or keep the original tiles. Edit `assets/tiles.png` for scenery.

## Draw your character

Open **Sprites** in RGB Studio. Crossroads starts with a 16×16 courier. Choose **Draw**, pick a shade, and paint directly across tile boundaries. The lightest shade is transparent in the game. Use **Face left** to check the mirror. Pause the animation to preview the selected pose. Duplicate a pose to add another step or adjust ticks per pose to change the speed. Save and play to see your changes. In the browser, run `rgb edit` and choose **Edit character** to paint an existing pose.

Turn on **Show collision box** to see where the character bumps into walls. The default 8×8 box starts four pixels in from each side. The hat and backpack can overlap scenery. The camera follows the center of the artwork. Resizing centers all poses and crops anything outside the new frame. Undo restores the cropped pixels. Changes to dimensions or collision may also change the player coordinates in `tests/smoke.json`.

## Use a metasprite in another SDK game

A metasprite groups 8×8 hardware sprites into one actor. Reserve consecutive slots for each actor. For example, two 16×16 actors can start at slots 0 and 4. The SDK accepts rectangular frames, including 8×16, 16×24 and 32×32.

```rust
// Crossroads has no room placements, so objects.bin holds just the descriptor.
const HERO: Metasprite = Metasprite::from_bytes(include_bytes!("../assets/objects.bin"));
let mut player = WorldPoint { x: 152, y: 136 };
let mut camera = Camera::new(&mut screen, &WORLD, HERO.focus(player));
let (mut pose, mut elapsed) = (0, 0);
camera.metasprite(&mut screen, 0, &HERO, player, pose, false);
screen.present();

// Each update, after reading movement and direction
if WORLD.step_box(&mut player, dx, dy, HERO.hitbox()) {
    HERO.advance(&mut pose, &mut elapsed);
} else {
    (pose, elapsed) = (0, 0);
}
camera.follow(&mut screen, HERO.focus(player));
camera.metasprite(&mut screen, 0, &HERO, player, pose, facing_left);
screen.present();
```

For fixed screen coordinates use `HERO.draw(&mut screen, 0, (x, y), pose, facing_left)`. Negative coordinates clip individual parts. Call `HERO.hide(&mut screen, 0)` before reusing the slots. Use `Map::fits_box` for a fixed room and `Hitbox::overlaps` between actors. The box stays in place when facing left.

In a game with `assets/world.json`, the optional `assets/metasprite.json` defines one editable character. Its `width` and `height` are multiples of eight pixels. Each entry in `frames` is a row-major string of shades 0–3. `ticks` gives updates per pose (1–255) and `hitbox` is [left, top, width, height] in pixels. The compiler appends a nine-byte descriptor to the room placements in `objects.bin`. It packs each pose and its horizontal mirror into `tiles.bin` from tile 40. This keeps the original eight tiles from `sprites.png` available. For custom tile banks, use `Metasprite::new` with the first tile and the same ordering.

Each 16×16 pose uses four sprite slots, two on each covered line, and eight tiles including its mirror. The hardware allows 40 slots and 10 per line across **all** actors. The compiler checks one character and the available 216 tiles. Use the Cartridge panel to measure the whole scene. Large characters may need multiple display updates. Test scrolling, especially when several actors move together.

## Use the camera with a single 8×8 sprite

See `src/lib.rs` for the cartridge setup. Call `.for_scrolling()` on the game's exclusive `Dmg` handle before passing it to `Screen::new`. Reuse that screen throughout the game.

```rust
// One byte per tile in row order. Pick two solid tile IDs.
static WORLD: World = World::new(&landscape(), 40, 36, [1, 7]);
let mut player = WorldPoint { x: 156, y: 140 };
let mut camera = Camera::new(&mut screen, &WORLD, player);
camera.sprite(&mut screen, 0, player, 32, false);
screen.present();

// Each frame, after reading dx and dy from the D-pad
WORLD.step(&mut player, dx, dy);
camera.follow(&mut screen, player);
camera.sprite(&mut screen, 0, player, 32, dx < 0);
screen.present();
```

- Use world pixels for an actor's top left. `WorldPoint::at(Cell(x, y))` converts a tile position. `World::step` moves at most one pixel per axis and checks the whole 8×8 footprint.
- Call `follow` once per frame before drawing actors. For a room slide, call `camera.pan_to(&mut screen, WorldPoint { x: 160, y: 0 })` in its place until it returns true. The destination is the screen's top left in world pixels. Keep drawing and presenting during the slide.
- Draw moving actors with `camera.sprite`. It clips at the edges and hides offscreen actors. Use `screen.sprite` with a separate slot for a fixed score or health icon.
- For a teleport, create a new camera to reload the map with the display off. `screen.draw_room` restores the origin for fixed rooms. Create a fresh camera to resume scrolling.
- The map must cover at least 20×18 tiles. Each dimension fits in a byte. Keep the complete tile slice addressable while playing. This starter uses 1,440 bytes and needs no bank changes.
- A diagonal step uses up to ten video writes. The screen batches sixteen, leaving six for sprite changes on that step. Extra writes or expensive game logic can take another frame.

Run `rgb test` for a walk to all four edges. The replay checks camera and player coordinates separately. With PyBoy installed, run `rgb test --compare` to compare both emulators. Run `rgb build` to create the cartridge under `target/cartridge/`.
