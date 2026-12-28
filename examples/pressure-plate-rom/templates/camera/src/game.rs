//! Crossroads. Four editable rooms share a continuous 320×288 landscape.
use rgb_game::{Button, Camera, Metasprite, Screen, World, WorldPoint};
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

const HERO: Metasprite = Metasprite::from_bytes(include_bytes!("../assets/objects.bin"));

pub struct Room {
    pub player: WorldPoint,
    pub camera: Camera<'static>,
    left: bool,
    pose: u8,
    elapsed: u8,
}

impl Room {
    pub fn new(screen: &mut Screen<impl FrameIo>) -> Self {
        let (width, height) = HERO.dimensions();
        let player = WorldPoint {
            x: 160 - u16::from(width / 2),
            y: 144 - u16::from(height / 2),
        };
        Self {
            player,
            camera: Camera::new(screen, &WORLD, HERO.focus(player)),
            left: false,
            pose: 0,
            elapsed: 0,
        }
    }

    pub fn step(&mut self, screen: &mut Screen<impl FrameIo>) {
        let keys = screen.input();
        let dx = keys.held(Button::Right) as i8 - keys.held(Button::Left) as i8;
        let dy = keys.held(Button::Down) as i8 - keys.held(Button::Up) as i8;
        if WORLD.step_box(&mut self.player, dx, dy, HERO.hitbox()) {
            HERO.advance(&mut self.pose, &mut self.elapsed);
            if dx != 0 {
                self.left = dx < 0;
            }
        } else {
            self.pose = 0;
            self.elapsed = 0;
        }
        self.camera.follow(screen, HERO.focus(self.player));
    }

    pub fn draw(&self, screen: &mut Screen<impl FrameIo>) {
        self.camera.metasprite(
            screen,
            0,
            &HERO,
            self.player,
            self.pose,
            self.left,
        );
    }
}
