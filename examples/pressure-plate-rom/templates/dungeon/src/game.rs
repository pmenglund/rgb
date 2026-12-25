//! Ember Vault. Coordinates in this file are screen pixels or eight-pixel cells.
use rgb_game::{Animation, Button, Cell, Exit, Input, Map, Point, Scene, Screen, Sprite};
use rgb_hal::FrameIo;

const HALL: u8 = 0;
const CRYPT: u8 = 1;
const VAULT: u8 = 2;
const WEST: Cell = Cell(1, 9);
const EAST: Cell = Cell(18, 9);
const KEY: Cell = Cell(5, 9);
const CHEST: Cell = Cell(14, 9);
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
const fn map(index: usize) -> Map {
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
    left: bool,
    redraw: Redraw,
}

impl Room {
    pub fn new() -> Self {
        Self {
            scene: Scene {
                room: HALL,
                player: Point::at(Cell(9, 9)),
            },
            key: false,
            unlocked: false,
            won: false,
            hits: 0,
            bat: Point::at(Cell(10, 5)),
            clock: 0,
            moving: false,
            left: false,
            redraw: Redraw::Room,
        }
    }

    fn enter(&mut self, at: Cell, to: u8, spawn: Cell) {
        if self.scene.enter(&MAPS, Exit { at, to, spawn }) {
            self.redraw = Redraw::Room;
            self.clock = 0;
            self.moving = false;
            self.bat = Point::at(Cell(10, 5));
        }
    }

    pub fn step(&mut self, input: Input) {
        if self.won {
            if input.pressed(Button::Start) {
                *self = Self::new();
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
                    }
                }
            }
            CRYPT => {
                let t = self.clock & 127;
                self.bat.y = 40 + if t < 64 { t } else { 127 - t };
                if self.scene.player.overlaps(self.bat) {
                    self.hits = self.hits.saturating_add(1);
                    self.scene.player = Point::at(if self.key { KEY } else { Cell(16, 9) });
                    return;
                }
                if cell == KEY && !self.unlocked && !self.key {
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
                    self.scene.player = Point::at(Cell(15, 9));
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
                _ => {}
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
