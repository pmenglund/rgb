//! Crossroads. Four editable rooms share a continuous 320×288 landscape.
use rgb_game::{Button, Camera, Screen, World, WorldPoint};
use rgb_hal::FrameIo;

// Stitch once at compile time. The two shared borders become roads.
const fn landscape() -> [u8; 40 * 36] {
    let rooms: &[u8; 4 * 360] = include_bytes!("../assets/cells.bin");
    let mut tiles = [0; 40 * 36];
    let mut i = 0;
    while i < tiles.len() {
        let x = i % 40;
        let y = i / 40;
        let room = y / 18 * 2 + x / 20;
        let tile = rooms[room * 360 + y % 18 * 20 + x % 20];
        tiles[i] = if x == 0 || x == 39 || y == 0 || y == 35 {
            tile
        } else if x == 19 || x == 20 || y == 17 || y == 18 {
            4
        } else {
            tile
        };
        i += 1;
    }
    tiles
}

static WORLD: World = World::new(&landscape(), 40, 36, [1, 7]);

pub struct Room {
    pub player: WorldPoint,
    pub camera: Camera<'static>,
    left: bool,
    stride: u8,
}

impl Room {
    pub fn new(screen: &mut Screen<impl FrameIo>) -> Self {
        let player = WorldPoint { x: 156, y: 140 };
        Self {
            player,
            camera: Camera::new(screen, &WORLD, player),
            left: false,
            stride: 0,
        }
    }

    pub fn step(&mut self, screen: &mut Screen<impl FrameIo>) {
        let keys = screen.input();
        let dx = keys.held(Button::Right) as i8 - keys.held(Button::Left) as i8;
        let dy = keys.held(Button::Down) as i8 - keys.held(Button::Up) as i8;
        if WORLD.step(&mut self.player, dx, dy) {
            self.stride = self.stride.wrapping_add(1);
            if dx != 0 {
                self.left = dx < 0;
            }
        } else {
            self.stride = 0;
        }
        self.camera.follow(screen, self.player);
    }

    pub fn draw(&self, screen: &mut Screen<impl FrameIo>) {
        let tile = 32 + ((self.stride >> 3) & 1);
        self.camera.sprite(screen, 0, self.player, tile, self.left);
    }
}
