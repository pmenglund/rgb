//! Ember Vault. Coordinates in this file are screen pixels or eight-pixel cells.
use rgb_game::{Animation, Button, Cell, Exit, Map, Point, Scene, Screen, Sprite};
use rgb_game::{Effect, SaveFile};
use rgb_hal::{FrameIo, GameIo};

const HALL: u8 = 0;
const CRYPT: u8 = 1;
const VAULT: u8 = 2;
const WEST: Cell = Cell(1, 9);
const EAST: Cell = Cell(18, 9);
// World order, then alphabetical within each room.
const OBJECTS: &[u8; 8] = include_bytes!("../assets/objects.bin");
const HERO: Cell = Cell(OBJECTS[0], OBJECTS[1]);
const ROOST: Cell = Cell(OBJECTS[2], OBJECTS[3]);
const KEY: Cell = Cell(OBJECTS[4], OBJECTS[5]);
const CHEST: Cell = Cell(OBJECTS[6], OBJECTS[7]);
const _: () = assert!(ROOST.1 <= 8 && CHEST.0 < 18);
const PICKUP: Effect = Effect {
    period: 1900,
    volume: 10,
    decay: 1,
};
const HIT: Effect = Effect {
    period: 730,
    volume: 12,
    decay: 1,
};
const OPEN: Effect = Effect {
    period: 1650,
    volume: 9,
    decay: 2,
};
const WIN: Effect = Effect {
    period: 1950,
    volume: 12,
    decay: 3,
};
const SAVE: Effect = Effect {
    period: 1800,
    volume: 7,
    decay: 1,
};
const WALK: Animation = Animation {
    first: 32,
    frames: 2,
    ticks: 6,
};
const BAT: Animation = Animation {
    first: 34,
    frames: 2,
    ticks: 8,
};

const ROOMS: &[u8; 3 * 360] = include_bytes!("../assets/cells.bin");
const fn map(index: usize) -> Map<'static> {
    Map {
        tiles: &ROOMS.as_chunks::<360>().0[index],
        solid: [1, 7],
    }
}
static MAPS: [Map; 3] = [map(0), map(1), map(2)];

enum Redraw {
    Room,
    Tiles,
    None,
}

pub struct Room {
    pub scene: Scene,
    pub key: bool,
    pub unlocked: bool,
    pub won: bool,
    pub hits: u8,
    pub bat: Point,
    pub clock: u8,
    pub moving: bool,
    pub best: u8,
    show_best: bool,
    clear_best: bool,
    left: bool,
    redraw: Redraw,
}

impl Room {
    pub fn new() -> Self {
        Self {
            scene: Scene {
                room: HALL,
                player: Point::at(HERO),
            },
            key: false,
            unlocked: false,
            won: false,
            hits: 0,
            bat: Point::at(ROOST),
            clock: 0,
            moving: false,
            best: 0,
            show_best: false,
            clear_best: false,
            left: false,
            redraw: Redraw::Room,
        }
    }

    fn enter(&mut self, at: Cell, to: u8, spawn: Cell) {
        if self.scene.enter(&MAPS, Exit { at, to, spawn }) {
            self.redraw = Redraw::Room;
            self.clock = 0;
            self.moving = false;
            self.bat = Point::at(ROOST);
        }
    }

    pub fn restore(&mut self, [room, x, y, flags, hits, best]: [u8; 6]) {
        let player = Point { x, y };
        if room <= VAULT
            && MAPS[room as usize].fits(player)
            && best <= 9
            && matches!(flags, 0 | 1 | 2 | 6)
            && (room != VAULT || flags & 2 != 0)
            && (flags != 6 || room == VAULT)
        {
            self.scene = Scene { room, player };
            self.key = flags == 1;
            self.unlocked = flags & 2 != 0;
            self.won = flags == 6;
            self.hits = hits;
            self.best = best;
        }
    }

    fn checkpoint(&self, screen: &mut Screen<impl FrameIo + GameIo>, file: &mut SaveFile) -> bool {
        let flags = self.key as u8 | (self.unlocked as u8) << 1 | (self.won as u8) << 2;
        screen.save(
            file,
            [
                self.scene.room,
                self.scene.player.x,
                self.scene.player.y,
                flags,
                self.hits,
                self.best,
            ],
        )
    }

    pub fn step(&mut self, screen: &mut Screen<impl FrameIo + GameIo>, file: &mut SaveFile) {
        let input = screen.input();
        if self.show_best != input.held(Button::B) {
            self.clear_best = self.show_best;
            self.show_best = !self.show_best;
            self.redraw = Redraw::Tiles;
        }
        if input.pressed(Button::Select) && self.checkpoint(screen, file) {
            screen.play(SAVE);
        }
        if self.won {
            if input.pressed(Button::Start) {
                *self = Self {
                    best: self.best,
                    ..Self::new()
                };
                self.checkpoint(screen, file);
            }
            return;
        }
        self.clock = self.clock.wrapping_add(1);
        let (dx, dy) = input.direction();
        if dx != 0 {
            self.left = dx < 0;
        }
        let previous = self.scene.player;
        self.moving = self
            .scene
            .player
            .move_by(&MAPS[self.scene.room as usize], dx, dy);
        // The locked arch is a dynamic obstacle independent of the floor map.
        if self.scene.room == HALL
            && !self.key
            && !self.unlocked
            && self.scene.player.overlaps(Point::at(EAST))
        {
            self.scene.player = previous;
            self.moving = false;
        }
        let cell = self.scene.player.cell();
        match self.scene.room {
            HALL => {
                if cell == WEST {
                    self.enter(WEST, CRYPT, Cell(16, 9));
                } else if cell == EAST && (self.unlocked || self.key) {
                    self.enter(EAST, VAULT, Cell(3, 9));
                    if self.scene.room == VAULT {
                        self.key = false;
                        self.unlocked = true;
                        screen.play(OPEN);
                    }
                }
            }
            CRYPT => {
                let t = self.clock & 127;
                self.bat.y = ROOST.1 * 8 + if t < 64 { t } else { 127 - t };
                if self.scene.player.overlaps(self.bat) {
                    screen.play(HIT);
                    self.hits = self.hits.saturating_add(1);
                    self.scene.player = Point::at(if self.key { KEY } else { Cell(16, 9) });
                    return;
                }
                if cell == KEY && !self.unlocked && !self.key {
                    screen.play(PICKUP);
                    self.key = true;
                    self.redraw = Redraw::Tiles;
                } else if cell == EAST {
                    self.enter(EAST, HALL, Cell(3, 9));
                }
            }
            _ => {
                if cell == WEST {
                    self.enter(WEST, HALL, Cell(16, 9));
                } else if self.scene.player.overlaps(Point::at(CHEST)) && input.pressed(Button::A) {
                    self.won = true;
                    self.scene.player = Point::at(Cell(CHEST.0 + 1, CHEST.1));
                    self.best = self.best.max(9u8.saturating_sub(self.hits.min(8)));
                    self.checkpoint(screen, file);
                    screen.play(WIN);
                    self.moving = false;
                    self.redraw = Redraw::Tiles;
                }
            }
        }
    }

    pub fn draw(&mut self, screen: &mut Screen<impl FrameIo>) {
        if !matches!(self.redraw, Redraw::None) {
            if matches!(self.redraw, Redraw::Room) {
                screen.draw_room(&MAPS[self.scene.room as usize]);
            }
            if self.key {
                screen.draw_tile(Cell(17, 1), 11);
            }
            match self.scene.room {
                HALL => screen.draw_tile(EAST, if self.unlocked || self.key { 9 } else { 10 }),
                CRYPT => screen.draw_tile(
                    KEY,
                    if self.key || self.unlocked {
                        MAPS[CRYPT as usize].tile(KEY).unwrap()
                    } else {
                        11
                    },
                ),
                VAULT if self.won => {
                    screen.draw_tile(CHEST, 13);
                    for (i, tile) in [26, 27, 28].iter().enumerate() {
                        screen.draw_tile(Cell(8 + i as u8, 5), *tile);
                    }
                }
                VAULT => screen.draw_tile(CHEST, 12),
                _ => {}
            }
            if self.show_best {
                for i in 0..9 {
                    screen.draw_tile(Cell(5 + i, 0), if i < self.best { 11 } else { 0 });
                }
            } else if self.clear_best {
                self.clear_best = false;
                for i in 0..9 {
                    let cell = Cell(5 + i, 0);
                    screen.draw_tile(cell, MAPS[self.scene.room as usize].tile(cell).unwrap());
                }
            }
            self.redraw = Redraw::None;
        }
        let tile = if self.moving {
            WALK.tile(self.clock)
        } else {
            32
        };
        screen.sprite(
            0,
            Some(Sprite {
                pos: self.scene.player,
                tile,
                flip_x: self.left,
            }),
        );
        screen.sprite(
            1,
            if self.scene.room == CRYPT {
                Some(Sprite {
                    pos: self.bat,
                    tile: BAT.tile(self.clock),
                    flip_x: false,
                })
            } else {
                None
            },
        );
    }
}
