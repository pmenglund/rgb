// Hold Left or Right to run. Press A on solid ground to jump four tiles.
pub type Cell = (u8, u8);
pub const PLAYER_TILE: u8 = 2;
const TERRAIN: &[u8; 360] = include_bytes!("../assets/cells.bin");

pub struct Room {
    pub player: Cell,
    rise: u8,
    delay: u8,
}

impl Room {
    pub fn new() -> Self {
        Self {
            player: (2, 16),
            rise: 0,
            delay: 0,
        }
    }

    pub fn ground(&self, (x, y): Cell) -> u8 {
        TERRAIN[usize::from(y) * 20 + usize::from(x)]
    }

    fn solid(&self, cell: Cell) -> bool {
        matches!(self.ground(cell), 1 | 7)
    }

    pub fn step(&mut self, held: u8, pressed: u8) {
        let (mut x, y) = self.player;
        if pressed & 16 != 0 && self.solid((x, y + 1)) {
            self.rise = 4;
            self.delay = 0;
        }
        if self.delay != 0 {
            self.delay -= 1;
            return;
        }
        self.delay = 5;
        let next = match held & 3 {
            1 => x + 1,
            2 => x - 1,
            _ => x,
        };
        if !self.solid((next, y)) {
            x = next;
        }
        if self.rise > 0 && !self.solid((x, y - 1)) {
            self.rise -= 1;
            self.player = (x, y - 1);
        } else {
            self.rise = 0;
            self.player = if self.solid((x, y + 1)) {
                (x, y)
            } else {
                (x, y + 1)
            };
        }
    }
}
