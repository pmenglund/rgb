// SPDX-License-Identifier: MIT
// Replace src/game.rs in a disposable camera starter. Alternate 16 visible
// tiles on every frame. Press A to replace the map at a distant origin.
use rgb_game::{Button, Camera, Cell, Screen, World, WorldPoint};
use rgb_hal::FrameIo;

const fn pattern() -> [u8; 83 * 75] {
    let mut tiles = [0; 83 * 75];
    let mut i = 0;
    while i < tiles.len() {
        tiles[i] = ((i ^ (i >> 5)) & 7) as u8;
        i += 1;
    }
    tiles
}

static MAP: World = World::new(&pattern(), 83, 75, [1, 7]);

pub struct Room {
    pub player: WorldPoint,
    pub camera: Camera<'static>,
    phase: u8,
}

impl Room {
    pub fn new(screen: &mut Screen<impl FrameIo>) -> Self {
        let player = WorldPoint { x: 76, y: 68 };
        Self {
            player,
            camera: Camera::new(screen, &MAP, player),
            phase: 0,
        }
    }

    pub fn step(&mut self, screen: &mut Screen<impl FrameIo>) {
        self.phase ^= 1;
        if screen.input().pressed(Button::A) {
            self.player = WorldPoint { x: 656, y: 592 };
            self.camera = Camera::new(screen, &MAP, self.player);
        }
    }

    pub fn draw(&self, screen: &mut Screen<impl FrameIo>) {
        if self.camera.origin().x == 0 {
            for x in 0..16 {
                screen.draw_tile(Cell(x, 0), self.phase);
            }
        }
    }
}
