use crate::world::{gust, LAST, ROOMS, SECRETS, STONE};

pub const RIGHT: u8 = 1;
pub const LEFT: u8 = 2;
pub const UP: u8 = 4;
pub const A: u8 = 16;
pub const B: u8 = 32;
pub const START: u8 = 128;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Mode {
    Title,
    Quest,
    Play,
    Pause,
    Victory,
    Over,
    End,
    Credits,
}

#[derive(Clone, Copy)]
pub struct Game {
    pub mode: Mode,
    pub realm: u8,
    pub room: u8,
    pub x: u8,
    pub y: u8,  // feet, in pixels
    pub vy: i8, // quarter pixels per tick
    pub grounded: bool,
    pub lifted: bool,
    pub glide: bool,
    pub left: bool,
    pub time: u8,
    pub hearts: u8,
    pub lives: u8,
    pub runes: u8, // two bits per realm
    pub checkpoint: bool,
    pub continued: bool,
    pub shield: u8,
    pub magic: u8,
    pub bolt_x: u8,
    pub bolt_y: u8,
    pub bolt_left: bool,
    pub defeated: bool,
    safe_x: u8,
    safe_y: u8,
    previous: u8,
}

impl Game {
    pub const fn new() -> Self {
        Self {
            mode: Mode::Title,
            realm: 0,
            room: 0,
            x: 20,
            y: 104,
            vy: 0,
            grounded: true,
            lifted: false,
            glide: false,
            left: false,
            time: 0,
            hearts: 3,
            lives: 3,
            runes: 0,
            checkpoint: false,
            continued: false,
            shield: 0,
            magic: 0,
            bolt_x: 0,
            bolt_y: 0,
            bolt_left: false,
            defeated: false,
            safe_x: 20,
            safe_y: 104,
            previous: 0,
        }
    }

    pub fn scene(&self) -> u8 {
        self.realm * 16 + self.room
    }
    pub fn local(&self) -> u8 {
        (self.runes >> (self.realm * 2)) & 3
    }
    pub fn parts(&self) -> u8 {
        let r = self.local();
        (r & 1) + (r >> 1)
    }
    pub fn scroll(&self) -> u8 {
        self.x.saturating_sub(80).min(96)
    }
    pub fn secret(&self) -> u8 {
        if self.room == SECRETS[0] {
            1
        } else if self.room == SECRETS[1] {
            2
        } else {
            0
        }
    }
    // A hidden low route behind the falls alternates with a high shelf.
    pub fn rune_y(&self) -> u8 {
        if (self.room == SECRETS[1]) != (self.realm == 1) {
            96
        } else {
            48
        }
    }
    pub fn wind(&self) -> bool {
        gust(self.realm, self.room)
    }
    pub fn gusting(&self) -> bool {
        self.wind() && (self.time & 127) >= 48
    }
    pub fn goal(&self) -> bool {
        self.room == LAST && self.x >= 193 && self.grounded && self.y == 80
    }
    pub fn giant(&self) -> bool {
        matches!(self.room, 5 | 13) && !self.wind()
    }
    pub fn enemy(&self) -> bool {
        !self.defeated
            && self.room != 0
            && self.room != STONE
            && self.room != LAST
            && !self.wind()
            && (self.room != 1 || self.realm != 0)
    }
    pub fn foe(&self) -> (u8, u8) {
        let phase = self.time & 127;
        let swing = if phase < 64 { phase } else { 127 - phase };
        let y = if self.giant() { 88 } else { 62 + (swing >> 1) };
        (95 + swing, y)
    }
    fn land(&mut self, x: u8, y: u8) {
        self.safe_x = x;
        self.safe_y = y;
        self.y = y;
        self.vy = 0;
        self.grounded = true;
        self.lifted = false;
        self.glide = false;
    }
    fn enter(&mut self, room: u8, from_right: bool) {
        self.room = room;
        self.left = from_right;
        self.defeated = false;
        self.magic = 0;
        self.x = if from_right { 242 } else { 14 };
        self.land(self.x, 104);
    }
    fn restart(&mut self) {
        self.checkpoint = false;
        self.shield = 0;
        self.time = 0;
        self.enter(0, false);
        self.mode = Mode::Play;
    }
    fn hurt(&mut self, fall: bool) {
        if self.shield == 0 || fall {
            self.hearts -= 1;
            self.shield = 80;
            if self.hearts == 0 {
                self.lives -= 1;
                if self.lives == 0 {
                    self.mode = Mode::Over;
                    self.time = 0;
                    return;
                }
                self.hearts = 3;
                self.enter(if self.checkpoint { STONE } else { 0 }, false);
                return;
            }
        }
        if fall {
            self.x = self.safe_x;
            self.land(self.safe_x, self.safe_y);
            self.magic = 0;
        }
    }

    #[cfg(feature = "multicart")]
    pub fn restore(&mut self, progress: rgb_arcade::saves::Progress) {
        use rgb_arcade::saves::*;
        if let Progress::Raven {
            realm,
            runes,
            lives,
            flags,
        } = progress
        {
            self.realm = realm;
            self.runes = runes;
            self.lives = lives;
            self.continued = flags & CONTINUED != 0;
            self.checkpoint = flags & CHECKPOINT != 0;
            self.enter(if self.checkpoint { STONE } else { 0 }, false);
            self.mode = if flags & COMPLETE != 0 {
                Mode::Credits
            } else if flags & EXHAUSTED != 0 {
                Mode::End
            } else if lives == 0 {
                self.hearts = 0;
                Mode::Over
            } else {
                Mode::Play
            };
        }
    }

    #[cfg(feature = "multicart")]
    pub fn progress(&self) -> rgb_arcade::saves::Progress {
        use rgb_arcade::saves::*;
        let mut flags = self.checkpoint as u8 | ((self.continued as u8) << 1);
        if self.mode == Mode::Credits {
            flags |= COMPLETE;
        }
        if self.mode == Mode::End {
            flags |= EXHAUSTED;
        }
        Progress::Raven {
            realm: self.realm,
            runes: self.runes,
            lives: self.lives,
            flags,
        }
    }

    pub fn tick(&mut self, held: u8) {
        let down = held & !self.previous;
        self.previous = held;
        if self.mode != Mode::Play {
            self.menu(down);
            return;
        }
        if down & START != 0 {
            self.mode = Mode::Pause;
            return;
        }
        if down & UP != 0 && self.goal() {
            self.mode = Mode::Victory;
            self.time = 0;
            return;
        }
        self.time = self.time.wrapping_add(1);
        self.shield = self.shield.saturating_sub(1);
        self.magic = self.magic.saturating_sub(1);
        if down & A != 0 && (self.grounded || !self.lifted) {
            self.lifted = !self.grounded;
            self.grounded = false;
            self.vy = -14;
        }
        self.glide = held & A != 0 && !self.grounded && self.vy >= 0;
        if held & (LEFT | RIGHT) != 0 && self.time & 3 != 0 {
            self.left = held & LEFT != 0;
            if self.left && self.x <= 6 {
                if self.room > 0 && self.y <= 104 {
                    self.enter(self.room - 1, true);
                    return;
                }
            } else if !self.left && self.x >= 249 {
                if self.room < LAST && self.y <= 104 {
                    self.enter(self.room + 1, false);
                    return;
                }
            } else if self.left {
                self.x -= 1;
            } else {
                self.x += 1;
            }
        }
        let last = self.y;
        if self.glide {
            self.vy = 2;
            if self.gusting() && (65..185).contains(&self.x) {
                self.y = self.y.saturating_sub(self.time & 1).max(33);
            } else {
                self.y += self.time & 1;
            }
        } else {
            self.vy = (self.vy + 1).min(16);
            self.y = (self.y as i8).wrapping_add(self.vy >> 2) as u8;
            if self.y < 33 {
                self.y = 33;
                self.vy = 0;
            }
        }
        self.grounded = false;
        if self.vy >= 0 {
            let tx = self.x >> 3;
            for &(x, y, w) in &ROOMS[self.scene() as usize] {
                let top = y * 8;
                if tx >= x && tx < x + w && last <= top && self.y >= top {
                    self.land(self.x.clamp(x * 8 + 3, (x + w - 1) * 8 + 4), top);
                    break;
                }
            }
        }
        if self.y > 151 {
            self.hurt(true);
            return;
        }
        if self.room == STONE && self.x >= 37 {
            self.checkpoint = true;
        }
        if self.x.abs_diff(116) < 12 && self.y.abs_diff(self.rune_y()) < 12 {
            self.runes |= self.secret() << (self.realm * 2);
        }
        if self.magic == 0 && down & B != 0 {
            self.magic = 30;
            self.bolt_x = self.x;
            self.bolt_y = self.y - 9;
            self.bolt_left = self.left;
        }
        if self.magic > 7 {
            self.bolt_x = if self.bolt_left {
                self.bolt_x.saturating_sub(3)
            } else {
                self.bolt_x.saturating_add(3)
            };
        }
        if self.enemy() {
            let (x, y) = self.foe();
            if !self.giant()
                && self.magic > 7
                && x.abs_diff(self.bolt_x) < 14
                && y.abs_diff(self.bolt_y) < 14
            {
                self.defeated = true;
            } else if self.shield == 0 && x.abs_diff(self.x) < 12 && y.abs_diff(self.y - 8) < 13 {
                self.hurt(false);
            }
        }
    }

    fn menu(&mut self, down: u8) {
        use Mode::*;
        let accept = down & (A | START) != 0;
        if self.mode != Pause {
            self.time = self.time.saturating_add(1);
        }
        match self.mode {
            Title if accept => {
                self.mode = Quest;
                self.time = 0;
            }
            Quest if accept => self.restart(),
            Pause if down & START != 0 => self.mode = Play,
            Victory if self.time >= 192 && accept => {
                if self.realm == 2 {
                    self.mode = Credits;
                } else {
                    self.realm += 1;
                    self.restart();
                }
            }
            Over if !self.continued && down & B != 0 => self.mode = End,
            Over if accept => {
                if self.continued {
                    self.mode = End;
                } else {
                    self.continued = true;
                    self.lives = 3;
                    self.hearts = 3;
                    self.runes &= !(3 << (2 * self.realm));
                    self.restart();
                }
            }
            End | Credits if accept => {
                *self = Game::new();
                self.previous = down;
            }
            _ => (),
        }
    }
}
