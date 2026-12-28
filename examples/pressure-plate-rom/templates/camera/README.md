# Crossroads

Run `rgb play` and hold the D-pad to walk. Try a diagonal, then follow a road to the end. The map slides under your character until the camera reaches an edge. You can keep walking to the trees.

## Make your own map

Run `rgb edit` to paint the four 20×18 sections. Try planting a tree in the grass near a road. Save, then run `rgb play` and walk into it. Trees (tile 1) and water (tile 7) block movement as soon as any part of the player touches them. Walking diagonally into a wall lets you slide along it.

`assets/world.json` lists the sections in reading order. Keep all four entries. The first two form the top row, the last two the bottom row.

| West | East |
| --- | --- |
| grove (northwest) | pond (northeast) |
| meadow (southwest) | orchard (southeast) |

The `landscape` function in `src/game.rs` joins the sections at build time. It paints two roads over the shared borders, leaving the outside rim intact. Change that function to move the roads or keep the original tiles. Edit `assets/tiles.png` for scenery and `assets/sprites.png` for the two walking frames.

## Use the camera in another SDK game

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
