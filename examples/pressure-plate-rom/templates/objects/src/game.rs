//! Objects. Adapted from the MIT-licensed Relay starter.
// SPDX-License-Identifier: MIT
//! All level data and interactions come from assets/studio.json.
use rgb_game::{Button, Cell, Map, Point, SaveFile, Screen, Sprite};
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
const SCROLLING: bool = include_bytes!("../assets/cells.bin").len()
    != include_bytes!("../assets/objects.bin")[0] as usize * 360;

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
    // Offsets and dimensions occupy the spare bytes in slots 2–5.
    fn background(&self, id: u8) -> (&[u8], u8, u8) {
        let room = self.room(id);
        let start = u16::from_le_bytes([room[21], room[31]]) as usize;
        let (w, h) = (room[41], room[51]);
        (&self.maps[start..start + w as usize * h as usize], w, h)
    }
    fn clear(&self, id: u8, cell: Cell) -> bool {
        let Cell(x, y) = cell;
        if SCROLLING {
            let (map, w, h) = self.background(id);
            x < w && y < h && !matches!(map[y as usize * w as usize + x as usize], 1 | 7)
        } else {
            x < 20 && y < 18 && self.map(id).fits(Point::at(cell))
        }
    }
    fn actors(&self, id: u8) -> &[[u8; 10]] {
        self.room(id)[2..STRIDE].as_chunks::<10>().0
    }
}
#[path = "interaction.rs"]
mod interaction;

pub struct Room<'a> {
    world: &'a World,
    pub id: u8,
    pub player: Cell,
    pub power: u8,
    pub won: bool,
    pub hits: u8,
    pub audio_event: u8,
    #[cfg(rgb_inspect)]
    pub heard: [u16; 7],
    pub page: u8,
    initial: u8,
    clock: u8,
    #[cfg(rgb_inspect)]
    pub lifetime: u16,
    origin: Cell,
    moved: bool,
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
            audio_event: 0,
            #[cfg(rgb_inspect)]
            heard: [0; 7],
            page: 0,
            clock: 0,
            #[cfg(rgb_inspect)]
            lifetime: 1,
            origin: Cell(0, 0),
            moved: false,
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
            if self.world.clear(index, pos) {
                self.player = pos;
            }
            self.power = power;
            self.initial = initial;
            self.hits = hits;
        }
    }
    #[cfg(any(rgb_inspect, test))]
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
        // The enemy slot reserves byte 4 for patrol speed. Zero keeps the Relay cadence.
        let step = match obj[4] {
            8 => self.clock >> 3,
            32 => self.clock >> 5,
            _ => self.clock >> 4,
        } & 3;
        Cell(obj[1] + if step == 3 { 1 } else { step }, obj[2])
    }
    fn page_start(&self) -> usize {
        HEADER + self.world.data[0] as usize * STRIDE + (self.page - 1) as usize * 33
    }
    pub fn step(&mut self, screen: &mut Screen<impl FrameIo + GameIo>, file: &mut SaveFile) {
        self.audio_event = 0;
        let input = screen.input();
        if input.pressed(Button::Start) {
            #[cfg(rgb_inspect)]
            let next = self.lifetime.wrapping_add(1);
            *self = Self::new(self.world);
            self.audio_event = 1;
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
            if self.world.clear(self.id, next) {
                self.player = next;
                self.moved = SCROLLING;
            }
            self.delay = 6;
        }
        for (i, obj) in self.world.actors(self.id).iter().enumerate() {
            let kind = obj[0];
            if kind == 0 {
                break;
            }
            if kind == ENEMY {
                if self.drone(obj) == self.player {
                    self.audio_event = 2 + i as u8 * 2;
                    self.hits = self.hits.saturating_add(1);
                    self.power = self.initial;
                    self.enter(self.id);
                    // The hit event owns this cue, including an explicit Silent.
                    return;
                }
                continue;
            }
            if self.player != Cell(obj[1], obj[2]) || !input.pressed(Button::A) {
                continue;
            }
            self.interact(obj);
            if self.audio_event >= 2 {
                self.audio_event += i as u8 * 2;
            }
            return;
        }
    }
    pub fn draw(&mut self, screen: &mut Screen<impl FrameIo>) {
        if SCROLLING {
            // A stationary frame needs neither a map slice nor a camera update.
            if self.reload || self.moved {
                let room = self.world.room(self.id);
                let origin = Cell(
                    self.player.0.saturating_sub(10).min(room[41] - 20),
                    self.player.1.saturating_sub(9).min(room[51] - 18),
                );
                if self.reload {
                    let (tiles, width, _) = self.world.background(self.id);
                    screen.load_background(tiles, width);
                }
                if self.reload || self.origin != origin {
                    screen.scroll_background(origin);
                    self.origin = origin;
                }
                self.moved = false;
            }
        } else if self.reload {
            screen.draw_room(&self.world.map(self.id));
        }
        self.reload = false;
        let paused = self.page != 0;
        if self.dirty {
            let bottom = if SCROLLING {
                self.world.room(self.id)[51] - 1
            } else {
                17
            };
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
                    screen.background_tile(Cell(6 + i, bottom), tile);
                }
                screen.background_tile(Cell(6 + i, 0), 18 + ((self.power >> i) & 1));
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
                    _ => self.powered(obj),
                };
                screen.background_tile(Cell(obj[1], obj[2]), obj[3] + u8::from(lit));
            }
            if paused {
                let offset = self.page_start();
                for i in 0..32u8 {
                    screen.background_tile(
                        Cell(self.origin.0 + 2 + (i & 15), self.origin.1 + 14 + (i >> 4)),
                        self.world.data[offset + i as usize],
                    );
                }
            }
            self.dirty = false;
        }
        let tick = (self.clock / self.world.data[2]) % self.world.data[1];
        let project =
            |Cell(x, y): Cell| Cell(x.wrapping_sub(self.origin.0), y.wrapping_sub(self.origin.1));
        screen.sprite(
            0,
            (!paused).then_some(Sprite {
                pos: Point::at(project(self.player)),
                tile: 32 + tick,
                flip_x: false,
            }),
        );
        for (i, obj) in self.world.actors(self.id).iter().enumerate().take(SLOTS) {
            let enemy = if obj[0] == ENEMY && !paused {
                let cell = project(self.drone(obj));
                (cell.0 < 20 && cell.1 < 18).then(|| Sprite {
                    pos: Point::at(cell),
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
