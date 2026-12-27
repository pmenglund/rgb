//! Four independent guards protect one chest. Button edges are defeat events.
use rgb_game::{Button, Cell, Effect, Map, Point, SaveFile, Screen, Sprite};
use rgb_hal::{FrameIo, GameIo};

// One default, four overrides (zero inherits), then four switches linking the chest.
const PROPERTIES: &[u8; 10] = include_bytes!("../assets/guards.txt");

pub struct World {
    pub maps: [u8; include_bytes!("../assets/cells.bin").len()],
    pub data: [u8; include_bytes!("../assets/objects.bin").len()],
}

pub struct Room<'a> {
    world: &'a World,
    pub defeated: u8,
    pub unlocked: bool,
    pub sounds: u8,
    clock: u8,
    reload: bool,
}

impl<'a> Room<'a> {
    pub fn new(world: &'a World) -> Self {
        Self {
            world,
            defeated: 0,
            unlocked: false,
            sounds: 0,
            clock: 0,
            reload: true,
        }
    }
    pub fn restore(&mut self, _: [u8; 6]) {}
    pub fn speed(&self, id: usize) -> u8 {
        let n = PROPERTIES[id + 1] - b'0';
        if n == 0 {
            PROPERTIES[0] - b'0'
        } else {
            n
        }
    }
    fn defeat(&mut self, id: usize, screen: &mut Screen<impl FrameIo + GameIo>) {
        self.defeated |= 1 << id;
        let mut required = 0;
        for i in 0..4 {
            if PROPERTIES[5 + i] == b'1' {
                required |= 1 << i;
            }
        }
        if !self.unlocked && required != 0 && self.defeated & required == required {
            self.unlocked = true;
            self.sounds += 1;
            screen.play(Effect {
                period: 1790,
                volume: 9,
                decay: 3,
            });
        }
    }
    pub fn step(&mut self, screen: &mut Screen<impl FrameIo + GameIo>, _: &mut SaveFile) {
        self.clock = self.clock.wrapping_add(1);
        for (id, button) in [Button::Left, Button::Up, Button::Right, Button::Down]
            .into_iter()
            .enumerate()
        {
            if screen.input().pressed(button) {
                self.defeat(id, screen);
            }
        }
        if screen.input().pressed(Button::Start) {
            *self = Self::new(self.world);
        }
    }
    pub fn draw(&mut self, screen: &mut Screen<impl FrameIo>) {
        if self.reload {
            screen.draw_room(&Map {
                tiles: &self.world.maps.as_chunks::<360>().0[0],
                solid: [1, 7],
            });
            self.reload = false;
        }
        for i in 0..4 {
            let phase = self.clock.wrapping_mul(self.speed(i));
            let cell = Cell(
                self.world.data[6 + i * 10] + (phase >> 7),
                self.world.data[7 + i * 10],
            );
            let alive = self.defeated & (1 << i) == 0;
            screen.sprite(
                i as u8,
                alive.then_some(Sprite {
                    pos: Point::at(cell),
                    tile: 36 + ((phase >> 4) & 1),
                    flip_x: false,
                }),
            );
        }
        screen.draw_tile(Cell(10, 10), 14 + u8::from(self.unlocked));
    }
}
