//! Two rooms with authored visual tiles, separate collision and an editable walk cycle.
use rgb_game::{Button, Cell, Map, Point, SaveFile, Screen, Sprite};
use rgb_hal::{FrameIo, GameIo};

const COLLISION: &[u8; 721] = include_bytes!("../assets/collision.txt");

pub struct World {
    pub maps: [u8; include_bytes!("../assets/cells.bin").len()],
    pub data: [u8; include_bytes!("../assets/objects.bin").len()],
}
pub struct Room<'a> {
    world: &'a World,
    pub id: u8,
    pub player: Cell,
    pub clock: u8,
    pub trigger: bool,
    reload: bool,
}

impl<'a> Room<'a> {
    pub fn new(world: &'a World) -> Self {
        Self {
            world,
            id: 0,
            player: Cell(world.data[3], world.data[4]),
            clock: 0,
            trigger: false,
            reload: true,
        }
    }
    pub fn restore(&mut self, _: [u8; 6]) {}
    fn actors(&self) -> &[[u8; 10]] {
        let n = 5 + self.id as usize * 82;
        self.world.data[n..n + 80].as_chunks::<10>().0
    }
    pub fn frame(&self) -> u8 {
        (self.clock / self.world.data[2]) % self.world.data[1]
    }
    pub fn step(&mut self, screen: &mut Screen<impl FrameIo + GameIo>, _: &mut SaveFile) {
        self.clock = self.clock.wrapping_add(1);
        let input = screen.input();
        for (btn, dx, dy) in [
            (Button::Right, 1, 0),
            (Button::Down, 0, 1),
            (Button::Left, -1, 0),
            (Button::Up, 0, -1),
        ] {
            if input.pressed(btn) {
                let next = Cell(
                    self.player.0.wrapping_add_signed(dx),
                    self.player.1.wrapping_add_signed(dy),
                );
                if next.0 < 20
                    && next.1 < 18
                    && COLLISION[self.id as usize * 360 + next.1 as usize * 20 + next.0 as usize]
                        == b'0'
                {
                    self.player = next;
                }
            }
        }
        if input.pressed(Button::A) {
            for item in self.actors() {
                if Cell(item[1], item[2]) == self.player {
                    if item[0] == 1 {
                        let id = item[6];
                        let n = 3 + id as usize * 82;
                        self.id = id;
                        self.player = Cell(self.world.data[n], self.world.data[n + 1]);
                        self.reload = true;
                    } else if item[0] == 2 {
                        self.trigger = !self.trigger;
                        self.reload = true;
                    }
                    break;
                }
            }
        }
    }
    pub fn draw(&mut self, screen: &mut Screen<impl FrameIo>) {
        if self.reload {
            screen.draw_room(&Map {
                tiles: &self.world.maps.as_chunks::<360>().0[self.id as usize],
                solid: [1, 7],
            });
            for a in self.actors() {
                if a[0] != 0 {
                    screen.draw_tile(Cell(a[1], a[2]), a[3] + u8::from(a[0] == 2 && self.trigger));
                }
            }
            self.reload = false;
        }
        screen.sprite(
            0,
            Some(Sprite {
                pos: Point::at(self.player),
                tile: 32 + self.frame(),
                flip_x: false,
            }),
        );
    }
}
