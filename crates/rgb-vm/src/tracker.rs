//! hUGETracker song, instrument and subpattern playback on the Game Boy APU.
use super::{
    audio::{read, write},
    events::Events,
    graphics::Far,
    Cartridge, Error,
};

#[repr(C)]
#[derive(Clone, Copy)]
struct Channel {
    period: u16,
    target: u16,
    note: u8,
    high: u8,
    table: u16,
    table_row: u8,
    width: u8,
}
impl Channel {
    const EMPTY: Self = Self {
        period: 0,
        target: 0,
        note: 0,
        high: 0,
        table: 0,
        table_row: 0,
        width: 0,
    };
}

#[repr(C)]
pub struct Tracker {
    pub muted: u8,
    pub counter: u8,
    pub tick_index: u8,
    pub row_break: u8,
    pub next_order: u8,
    pub row: u8,
    pub order: u8,
    pub wave: u8,
    /// Linked address of the engine's hUGETrackerRoutine for script events.
    pub event_routine: u16,
    tempo: u8,
    order_bytes: u8,
    orders: [u16; 4],
    patterns: [u16; 4],
    instruments: [u16; 3],
    routines: u16,
    waves: u16,
    channels: [Channel; 4],
}
impl Tracker {
    pub const EMPTY: Self = Self {
        muted: 0,
        counter: 0,
        tick_index: 0,
        row_break: 0,
        next_order: 0,
        row: 0,
        order: 0,
        wave: 0,
        event_routine: 0,
        tempo: 0,
        order_bytes: 0,
        orders: [0; 4],
        patterns: [0; 4],
        instruments: [0; 3],
        routines: 0,
        waves: 0,
        channels: [Channel::EMPTY; 4],
    };
    /// Period, slide target, current note and trigger mask of each sound channel.
    pub fn channel_state(&self) -> [[u8; 6]; 4] {
        self.channels.map(|c| {
            let [pl, ph] = c.period.to_le_bytes();
            let [tl, th] = c.target.to_le_bytes();
            [pl, ph, tl, th, c.note, c.high]
        })
    }
    pub fn channel_address(&self) -> *const u8 {
        self.channels.as_ptr().cast()
    }
    pub fn set_position(&mut self, pattern: u8) {
        if self.row_break == 0 {
            self.row_break = 1;
        }
        self.next_order = pattern;
    }
}
// hUGETracker note table, written by SuperDisk (2019). See THIRD_PARTY_NOTICES.md.
const PERIOD: [u16; 72] = [
    44, 156, 262, 363, 457, 547, 631, 710, 786, 854, 923, 986, 1046, 1102, 1155, 1205, 1253, 1297,
    1339, 1379, 1417, 1452, 1486, 1517, 1546, 1575, 1602, 1627, 1650, 1673, 1694, 1714, 1732, 1750,
    1767, 1783, 1798, 1812, 1825, 1837, 1849, 1860, 1871, 1881, 1890, 1899, 1907, 1915, 1923, 1930,
    1936, 1943, 1949, 1954, 1959, 1964, 1969, 1974, 1978, 1982, 1985, 1988, 1992, 1995, 1998, 2001,
    2004, 2006, 2009, 2011, 2013, 2015,
];
fn tone(note: u8) -> Result<u16, Error> {
    PERIOD
        .get(usize::from(note))
        .copied()
        .ok_or(Error::InvalidNote(note))
}
fn poly(note: u8) -> u8 {
    let v = 63u8.wrapping_sub(note);
    if v < 7 {
        v
    } else {
        ((v / 4 - 1) << 4) | (4 + (v & 3))
    }
}
fn ptr(bank: u8, address: u16) -> Far {
    Far { bank, address }
}
fn port(ch: usize, reg: u16) -> u16 {
    0xff10 + 5 * ch as u16 + reg
}
#[cfg_attr(
    all(feature = "native-sm83", target_arch = "sm83"),
    link_section = ".rgb.audio"
)]
fn row_bytes(cart: &mut impl Cartridge, bank: u8, address: u16, row: u8) -> Result<[u8; 3], Error> {
    let src = ptr(bank, address).at(u16::from(row.wrapping_mul(3)));
    Ok([
        src.byte(cart)?,
        src.at(1).byte(cart)?,
        src.at(2).byte(cart)?,
    ])
}

impl Tracker {
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.audio"
    )]
    pub(super) fn start(&mut self, c: &mut impl Cartridge, song: Far) -> Result<(), Error> {
        let routine = self.event_routine;
        *self = Self::EMPTY;
        self.event_routine = routine;
        self.wave = 100;
        self.tempo = song.byte(c)?;
        self.order_bytes = ptr(song.bank, song.at(1).word(c)?).byte(c)?;
        for (i, o) in self.orders.iter_mut().enumerate() {
            *o = song.at(3 + 2 * i as u16).word(c)?;
        }
        for (i, o) in self.instruments.iter_mut().enumerate() {
            *o = song.at(11 + 2 * i as u16).word(c)?;
        }
        self.routines = song.at(17).word(c)?;
        self.waves = song.at(19).word(c)?;
        self.load_order(c, song.bank)
    }
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.audio"
    )]
    fn load_order(&mut self, c: &mut impl Cartridge, bank: u8) -> Result<(), Error> {
        for (i, p) in self.patterns.iter_mut().enumerate() {
            *p = ptr(bank, self.orders[i])
                .at(u16::from(self.order))
                .word(c)?;
        }
        Ok(())
    }
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.audio"
    )]
    fn waveform(&mut self, c: &mut impl Cartridge, bank: u8, wave: u8) -> Result<(), Error> {
        self.wave = wave;
        let src = ptr(bank, self.waves).at(u16::from(wave.rotate_left(4)));
        let pan = read(c, 0xff25)?;
        write(c, 0xff25, pan & 0xbb)?;
        write(c, 0xff1a, 0)?;
        for i in 0..16 {
            let v = src.at(i).byte(c)?;
            write(c, 0xff30 + i, v)?;
        }
        write(c, 0xff1a, 128)?;
        write(c, 0xff25, pan)
    }
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.audio"
    )]
    fn instrument(
        &mut self,
        c: &mut impl Cartridge,
        bank: u8,
        ch: usize,
        id: u8,
    ) -> Result<(), Error> {
        if id == 0 {
            self.channels[ch].high &= 127;
            return Ok(());
        }
        if self.muted & (1 << ch) != 0 {
            return Ok(());
        }
        let kind = ch.saturating_sub(1);
        let src = ptr(bank, self.instruments[kind]).at(6 * u16::from(id - 1));
        let mut bytes = [0; 6];
        for (i, b) in bytes.iter_mut().enumerate() {
            *b = src.at(i as u16).byte(c)?;
        }
        if ch == 3 {
            write(c, 0xff21, bytes[0])?;
            write(c, 0xff20, bytes[3] & 63)?;
            let a = &mut self.channels[ch];
            a.table = u16::from_le_bytes([bytes[1], bytes[2]]);
            a.table_row = 0;
            a.width = (bytes[3] & 128) >> 4;
            a.period |= u16::from(a.width);
            a.high = 128 | (bytes[3] & 64);
        } else {
            match ch {
                0 => {
                    for (i, &v) in bytes[..3].iter().enumerate() {
                        write(c, 0xff10 + i as u16, v)?;
                    }
                }
                1 => {
                    write(c, 0xff16, bytes[1])?;
                    write(c, 0xff17, bytes[2])?;
                }
                _ => {
                    write(c, 0xff1b, bytes[0])?;
                    write(c, 0xff1c, bytes[1])?;
                    if self.wave != bytes[2] {
                        self.waveform(c, bank, bytes[2])?;
                    }
                }
            }
            let a = &mut self.channels[ch];
            a.table = u16::from_le_bytes([bytes[3], bytes[4]]);
            a.table_row = 0;
            a.high = bytes[5];
        }
        Ok(())
    }
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.audio"
    )]
    fn play(&self, c: &mut impl Cartridge, ch: usize) -> Result<(), Error> {
        if self.muted & (1 << ch) != 0 {
            return Ok(());
        }
        let a = self.channels[ch];
        let mut pan = 0;
        if ch == 2 {
            pan = read(c, 0xff25)?;
            write(c, 0xff25, pan & 0xbb)?;
            write(c, 0xff1a, 0)?;
            write(c, 0xff1a, 255)?;
        }
        write(c, port(ch, 3), a.period as u8)?;
        write(
            c,
            port(ch, 4),
            a.high | if ch == 3 { 0 } else { (a.period >> 8) as u8 },
        )?;
        if ch == 2 {
            write(c, 0xff25, pan)?;
        }
        Ok(())
    }
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.audio"
    )]
    fn frequency(
        &mut self,
        c: &mut impl Cartridge,
        ch: usize,
        period: u16,
        high: u8,
    ) -> Result<(), Error> {
        if self.muted & (1 << ch) != 0 {
            return Ok(());
        }
        if ch == 3 {
            write(c, port(ch, 3), poly(period as u8) | self.channels[ch].width)?;
            write(c, port(ch, 4), high)
        } else {
            self.channels[ch].period = period;
            write(c, port(ch, 3), period as u8)?;
            write(c, port(ch, 4), high | (period >> 8) as u8)
        }
    }
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.audio"
    )]
    fn effect(
        &mut self,
        c: &mut impl Cartridge,
        events: &mut Events,
        bank: u8,
        ch: usize,
        effect: [u8; 2],
        table: bool,
    ) -> Result<bool, Error> {
        let [fx, value] = effect;
        let first = self.tick_index == 0;
        let ch_state = self.channels[ch];
        let audible = self.muted & (1 << ch) == 0;
        if fx == 0 && value == 0 {
            return Ok(true);
        }
        let lo = value & 15;
        let hi = value >> 4;
        let env = port(ch, 2);
        match fx {
            0 => {
                let offset = match self.counter.wrapping_sub(1) % 3 {
                    0 => lo,
                    1 => hi,
                    _ => 0,
                };
                self.frequency(c, ch, tone(ch_state.note.wrapping_add(offset))?, 0)?;
            }
            1 | 2 if !first || table => {
                let n = if fx == 1 {
                    ch_state.period.wrapping_add(u16::from(value))
                } else {
                    ch_state.period.wrapping_sub(u16::from(value))
                };
                self.frequency(c, ch, n, 0)?;
            }
            3 if first && !table => {
                self.channels[ch].target = tone(ch_state.note)?;
                return Ok(false);
            }
            3 => {
                let goal = ch_state.target;
                let period = if ch_state.period < goal {
                    ch_state.period.saturating_add(u16::from(value)).min(goal)
                } else {
                    ch_state.period.saturating_sub(u16::from(value)).max(goal)
                };
                self.channels[ch].period = period;
                self.channels[ch].high &= 127;
                self.frequency(c, ch, period, ch_state.high)?;
            }
            4 if !first || table => {
                let v = tone(ch_state.note)?
                    + if self.counter & hi == 0 {
                        u16::from(lo)
                    } else {
                        0
                    };
                self.frequency(c, ch, v, 0)?;
            }
            5 if first || table => write(c, 0xff24, value)?,
            6 => {
                let target = ptr(bank, self.routines).at(u16::from(lo) * 2).word(c)?;
                if target != 0 && target == self.event_routine {
                    if first {
                        events.queue_music(value);
                    }
                } else if !c.music_routine(bank, target, self.tick_index, ch as u8, value) {
                    return Err(Error::UnboundMusicRoutine(target));
                }
            }
            7 if first && !table => return Ok(false),
            7 if self.tick_index == value => self.play(c, ch)?,
            8 if first || table => write(c, 0xff25, value)?,
            9 if (first || table) && audible => match ch {
                2 => {
                    self.waveform(c, bank, value)?;
                    self.play(c, ch)?;
                }
                3 => {
                    let old = read(c, 0xff22)?;
                    write(c, 0xff22, (old & !8) | value)?;
                }
                _ => write(c, port(ch, 1), value)?,
            },
            10 if (first || table) && audible => {
                let volume = (read(c, env)? >> 4)
                    .saturating_sub(lo)
                    .saturating_add(hi)
                    .min(15);
                write(c, env, volume << 4)?;
                let old = read(c, env + 2)?;
                write(c, env + 2, old | 128)?;
                self.play(c, ch)?;
            }
            11 if first || table => self.set_position(value),
            12 if (first || table) && audible => {
                let volume = if ch == 2 {
                    match lo {
                        0 => 0,
                        1..=4 => 96,
                        5..=9 => 64,
                        _ => 32,
                    }
                } else if ch == 3 {
                    value.rotate_left(4)
                } else {
                    (read(c, env)? & 15) | value.rotate_left(4)
                };
                write(c, env, volume)?;
                if ch != 2 {
                    self.play(c, ch)?;
                }
            }
            13 if first || table => self.row_break = value,
            14 if self.tick_index == value && audible => {
                write(c, env, 0)?;
                if ch != 2 {
                    write(c, env + 2, 255)?;
                }
            }
            15 if first || table => self.tempo = value,
            _ => {}
        }
        Ok(true)
    }
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.audio"
    )]
    pub(super) fn tick(
        &mut self,
        c: &mut impl Cartridge,
        bank: u8,
        events: &mut Events,
    ) -> Result<(), Error> {
        for ch in 0..4 {
            let [note, code, value] = row_bytes(c, bank, self.patterns[ch], self.row)?;
            let fx = code & 15;
            if self.tick_index == 0 {
                let valid = note < 72;
                if valid {
                    self.channels[ch].note = note;
                    if ch == 3 {
                        self.channels[ch].period = u16::from(poly(note));
                    } else if fx != 3 {
                        self.channels[ch].period = tone(note)?;
                    }
                    self.instrument(c, bank, ch, code >> 4)?;
                }
                if self.effect(c, events, bank, ch, [fx, value], false)? && valid {
                    self.play(c, ch)?;
                }
            } else if self.muted & (1 << ch) == 0 && value != 0 {
                self.effect(c, events, bank, ch, [fx, value], false)?;
            }
            let a = self.channels[ch];
            if a.table != 0 {
                let [raw, code, arg] = row_bytes(c, bank, a.table, a.table_row)?;
                let jump = (code >> 4) | ((raw & 128) >> 3);
                self.channels[ch].table_row = if jump == 0 {
                    a.table_row.wrapping_add(1)
                } else {
                    jump - 1
                };
                let note = raw & 127;
                if note != 90 {
                    let n = note.wrapping_sub(36).wrapping_add(a.note);
                    self.frequency(
                        c,
                        ch,
                        if ch == 3 { u16::from(n) } else { tone(n)? },
                        a.high & 127,
                    )?;
                }
                self.effect(c, events, bank, ch, [code & 15, arg], true)?;
            }
        }
        self.counter = self.counter.wrapping_add(1);
        self.tick_index = self.tick_index.wrapping_add(1);
        if self.tick_index == self.tempo {
            self.tick_index = 0;
            let new_order = self.row_break != 0 || self.row == 63;
            if new_order {
                self.row = self.row_break.saturating_sub(1);
                self.row_break = 0;
                if self.next_order != 0 {
                    self.order = (self.next_order - 1).wrapping_mul(2);
                    self.next_order = 0;
                } else {
                    self.order = self.order.wrapping_add(2);
                    if self.order == self.order_bytes {
                        self.order = 0;
                    }
                }
                self.load_order(c, bank)?;
            } else {
                self.row = self.row.wrapping_add(1);
            }
        }
        Ok(())
    }
}
