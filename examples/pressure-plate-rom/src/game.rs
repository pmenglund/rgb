//! The game rules. The display and controller adapter live in lib.rs.
pub type Cell = (u8, u8);
pub const START: Cell = (6, 8);
pub const PLATE: Cell = (7, 9);
pub const DOOR: Cell = (9, 8);

pub const PLAYER_TILE: u8 = 2;
const WALL: u8 = 1;
const PILLAR: u8 = 7;
const CLOSED_DOOR: u8 = 8;
const OPEN_DOOR: u8 = 9;
const RAISED_PLATE: u8 = 10;
const LATCHED_PLATE: u8 = 11;
const TERRAIN: &[u8; 360] = include_bytes!(concat!(env!("OUT_DIR"), "/cells.bin"));

pub struct Room {
    pub player: Cell,
    pub door_open: bool,
}

impl Room {
    pub fn new() -> Self {
        Self {
            player: START,
            door_open: false,
        }
    }

    pub fn ground(&self, cell: Cell) -> u8 {
        if cell == DOOR {
            return if self.door_open {
                OPEN_DOOR
            } else {
                CLOSED_DOOR
            };
        }
        if cell == PLATE {
            return if self.door_open {
                LATCHED_PLATE
            } else {
                RAISED_PLATE
            };
        }
        if cell.0 == DOOR.0 {
            return WALL;
        }
        TERRAIN[usize::from(cell.1) * 20 + usize::from(cell.0)]
    }

    pub fn move_player(&mut self, pressed: u8) {
        let (x, y) = self.player;
        let next = match pressed & 15 {
            1 => (x + 1, y),
            2 => (x - 1, y),
            4 => (x, y - 1),
            8 => (x, y + 1),
            _ => return,
        };
        if matches!(self.ground(next), WALL | PILLAR | CLOSED_DOOR) {
            return;
        }
        self.player = next;
        if next == PLATE {
            self.door_open = true;
        }
    }
}
