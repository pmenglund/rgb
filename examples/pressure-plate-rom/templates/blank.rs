// Move once per press. Add your own rules in step().
pub type Cell = (u8, u8);
pub const PLAYER_TILE: u8 = 2;
const TERRAIN: &[u8; 360] = include_bytes!("../assets/cells.bin");

pub struct Room {
    pub player: Cell,
}

impl Room {
    pub fn new() -> Self {
        Self { player: (10, 9) }
    }

    pub fn ground(&self, (x, y): Cell) -> u8 {
        TERRAIN[usize::from(y) * 20 + usize::from(x)]
    }

    pub fn step(&mut self, _held: u8, pressed: u8) {
        let (x, y) = self.player;
        let next = match pressed & 15 {
            1 => (x + 1, y),
            2 => (x - 1, y),
            4 => (x, y - 1),
            8 => (x, y + 1),
            _ => return,
        };
        if !matches!(self.ground(next), 1 | 7) {
            self.player = next;
        }
    }
}
