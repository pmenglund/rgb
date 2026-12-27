//! Beacon Shift. All level data and interactions come from assets/studio.json.
use rgb_game::{Button, Cell, Effect, Map, Point, SaveFile, Screen, Sprite};
use rgb_hal::{FrameIo, GameIo};

const DOOR: u8 = 1;
const SWITCH: u8 = 2;
const PICKUP: u8 = 3;
const NPC: u8 = 4;
const ENEMY: u8 = 5;
const BEACON: u8 = 6;
const SLOTS: usize = 8;
const HEADER: usize = 3;
const STRIDE: usize = 82;

pub struct World {
    pub maps: [u8; include_bytes!("../assets/cells.bin").len()],
    pub data: [u8; include_bytes!("../assets/objects.bin").len()],
}
impl World {
    fn room(&self, id: u8) -> &[u8] {
        &self.data[HEADER + id as usize * STRIDE..]
    }
    fn map(&self, id: u8) -> Map<'_> {
        Map {
            tiles: &self.maps.as_chunks::<360>().0[id as usize],
            solid: [1, 7],
        }
    }
    fn actors(&self, id: u8) -> &[[u8; 10]] {
        self.room(id)[2..STRIDE].as_chunks::<10>().0
    }
}
fn powered(obj: &[u8; 10], power: u8) -> bool {
    power & obj[4] == obj[4] && (!matches!(obj[0], DOOR | BEACON) || power & obj[5] == 0)
}

pub struct Room<'a> {
    world: &'a World,
    pub id: u8,
    pub player: Cell,
    pub power: u8,
    pub won: bool,
    pub hits: u8,
    pub page: u8,
    initial: u8,
    clock: u8,
    #[cfg(rgb_inspect)]
    pub lifetime: u16,
    delay: u8,
    reload: bool,
    dirty: bool,
}
impl<'a> Room<'a> {
    pub fn new(world: &'a World) -> Self {
        Self {
            world,
            id: 0,
            player: Cell(world.data[3], world.data[4]),
            power: 0,
            initial: 0,
            won: false,
            hits: 0,
            page: 0,
            clock: 0,
            #[cfg(rgb_inspect)]
            lifetime: 1,
            delay: 0,
            reload: true,
            dirty: true,
        }
    }
    pub fn save_id(&self) -> u8 {
        self.world.room(self.id)[11]
    }
    fn enter(&mut self, id: u8) {
        #[cfg(rgb_inspect)]
        {
            self.lifetime = self.lifetime.wrapping_add(1);
        }
        let data = self.world.room(id);
        self.id = id;
        self.player = Cell(data[0], data[1]);
        self.initial = self.power;
        self.clock = 0;
        self.delay = 0;
        self.reload = true;
        self.dirty = true;
    }
    pub fn restore(&mut self, [id, x, y, power, initial, hits]: [u8; 6]) {
        let pos = Cell(x, y);
        // Byte 11 is the reserved byte of the first object slot.
        if let Some(index) = (0..self.world.data[0]).find(|&i| self.world.room(i)[11] == id) {
            self.enter(index);
            if x < 20 && y < 18 && self.world.map(index).fits(Point::at(pos)) {
                self.player = pos;
            }
            self.power = power;
            self.initial = initial;
            self.hits = hits;
        }
    }
    #[cfg(rgb_inspect)]
    pub fn clock(&self) -> u8 {
        self.clock
    }
    // The first two live sentries are enough for all rooms in this starter.
    // 255 is outside the map and means no such placement is alive.
    #[cfg(rgb_inspect)]
    pub fn sentry(&self, index: usize) -> Cell {
        self.world
            .actors(self.id)
            .iter()
            .filter(|obj| obj[0] == ENEMY)
            .nth(index)
            .map_or(Cell(255, 255), |obj| self.drone(obj))
    }
    fn drone(&self, obj: &[u8; 10]) -> Cell {
        let step = (self.clock >> 4) & 3;
        Cell(obj[1] + if step == 3 { 1 } else { step }, obj[2])
    }
    fn page_start(&self) -> usize {
        HEADER + self.world.data[0] as usize * STRIDE + (self.page - 1) as usize * 33
    }
    pub fn step(&mut self, screen: &mut Screen<impl FrameIo + GameIo>, file: &mut SaveFile) {
        let input = screen.input();
        if input.pressed(Button::Start) {
            #[cfg(rgb_inspect)]
            let next = self.lifetime.wrapping_add(1);
            *self = Self::new(self.world);
            #[cfg(rgb_inspect)]
            {
                self.lifetime = next;
            }
            return;
        }
        if self.page != 0 {
            if (input.pressed(Button::A) || input.pressed(Button::B))
                && (!self.won || self.world.data[self.page_start() + 32] != 0)
            {
                self.page =
                    if input.pressed(Button::A) && self.world.data[self.page_start() + 32] != 0 {
                        self.page + 1
                    } else {
                        0
                    };
                self.reload = true;
                self.dirty = true;
            }
            return;
        }
        if self.won {
            return;
        }
        if input.pressed(Button::Select) {
            screen.save(
                file,
                [
                    self.save_id(),
                    self.player.0,
                    self.player.1,
                    self.power,
                    self.initial,
                    self.hits,
                ],
            );
        }
        if input.pressed(Button::B) {
            self.power = self.initial;
            self.enter(self.id);
            return;
        }
        self.clock = self.clock.wrapping_add(1);
        let (dx, dy) = input.direction();
        if dx == 0 && dy == 0 {
            self.delay = 0
        } else if self.delay > 0 {
            self.delay -= 1
        } else {
            let next = Cell(
                self.player.0.wrapping_add_signed(dx),
                self.player.1.wrapping_add_signed(dy),
            );
            if self.world.map(self.id).fits(Point::at(next)) {
                self.player = next;
            }
            self.delay = 6;
        }
        for obj in self.world.actors(self.id) {
            let kind = obj[0];
            if kind == 0 {
                break;
            }
            if kind == ENEMY {
                if self.drone(obj) == self.player {
                    self.hits = self.hits.saturating_add(1);
                    self.power = self.initial;
                    self.enter(self.id);
                    screen.play(Effect {
                        period: 700,
                        volume: 9,
                        decay: 3,
                    });
                    return;
                }
                continue;
            }
            if self.player != Cell(obj[1], obj[2]) || !input.pressed(Button::A) {
                continue;
            }
            let ready = powered(obj, self.power);
            if ready {
                match kind {
                    DOOR => self.enter(obj[6]),
                    SWITCH => self.power ^= obj[5],
                    PICKUP | NPC => self.power |= obj[5],
                    BEACON => self.won = true,
                    _ => {}
                }
            }
            let branch = u8::from(!ready);
            if obj[7 + branch as usize] != 0 {
                self.page = obj[7 + branch as usize];
                self.reload = true;
            }
            screen.play(Effect {
                period: if ready { 1790 } else { 950 },
                volume: 10,
                decay: 2,
            });
            self.dirty = true;
            return;
        }
    }
    pub fn draw(&mut self, screen: &mut Screen<impl FrameIo>) {
        if self.reload {
            screen.draw_room(&self.world.map(self.id));
            self.reload = false;
        }
        let paused = self.page != 0;
        if self.dirty {
            // The bottom rail shows the goal of the first gated exit.
            let goal = self
                .world
                .actors(self.id)
                .iter()
                .find(|o| matches!(o[0], DOOR | BEACON) && (o[4] | o[5]) != 0);
            for i in 0..8 {
                if let Some(o) = goal {
                    let tile = if (o[4] | o[5]) & (1 << i) == 0 {
                        1
                    } else {
                        18 + ((o[4] >> i) & 1)
                    };
                    screen.draw_tile(Cell(6 + i, 17), tile);
                }
                screen.draw_tile(Cell(6 + i, 0), 18 + ((self.power >> i) & 1));
            }
            for obj in self.world.actors(self.id) {
                let kind = obj[0];
                if kind == 0 {
                    break;
                }
                if kind == ENEMY {
                    continue;
                }
                let lit = match kind {
                    SWITCH | PICKUP => self.power & obj[5] == obj[5],
                    _ => powered(obj, self.power),
                };
                screen.draw_tile(Cell(obj[1], obj[2]), obj[3] + u8::from(lit));
            }
            if paused {
                let offset = self.page_start();
                for i in 0..32u8 {
                    screen.draw_tile(
                        Cell(2 + (i & 15), 14 + (i >> 4)),
                        self.world.data[offset + i as usize],
                    );
                }
            }
            self.dirty = false;
        }
        let tick = (self.clock / self.world.data[2]) % self.world.data[1];
        screen.sprite(
            0,
            (!paused).then_some(Sprite {
                pos: Point::at(self.player),
                tile: 32 + tick,
                flip_x: false,
            }),
        );
        for (i, obj) in self.world.actors(self.id).iter().enumerate().take(SLOTS) {
            let enemy = if obj[0] == ENEMY && !paused {
                Some(Sprite {
                    pos: Point::at(self.drone(obj)),
                    tile: 36 + ((self.clock >> 3) & 1),
                    flip_x: false,
                })
            } else {
                None
            };
            screen.sprite(1 + i as u8, enemy);
        }
    }
}
