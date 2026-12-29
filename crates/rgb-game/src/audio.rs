//! Fixed-memory playback of trusted, host-compiled Studio audio. One tick = 1/64 s.
//! All addresses are little-endian offsets into one immutable bank. Zero is silence.
// SPDX-License-Identifier: MIT
pub const STUDIO_AUDIO_VERSION: u8 = 1;
pub trait Output {
    fn write(&mut self, address: u16, value: u8);
}

#[derive(Clone, Copy, Default)]
pub struct Cue {
    pub effect: u16,
    pub action: u8,
    pub track: u16,
}

fn word(data: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([data[i], data[i + 1]])
}

/// Two room events followed by success/hit and locked for each of eight slots.
pub fn cue(data: &[u8], room: u8, event: u8) -> Cue {
    let i = (room as usize * 18 + event as usize) * 5;
    Cue {
        effect: word(data, i),
        action: data[i + 2],
        track: word(data, i + 3),
    }
}

fn priority(data: &[u8], at: u16) -> u8 {
    if at == 0 {
        0
    } else {
        data[at as usize]
    }
}

#[derive(Clone, Copy)]
pub struct Player {
    pub base: u16,
    pub track: u16,
    pub effect: u16,
    pub ticks: u16,
    pub once: bool,
    music: u16,
    wait: u8,
    step: u16,
    duration: u8,
    borrowed: u8,
    notes: [u16; 4],
    paused: bool,
    voice: u16,
}
impl Default for Player {
    fn default() -> Self {
        Self::NEW
    }
}
impl Player {
    pub const NEW: Self = Self {
        base: 0,
        track: 0,
        effect: 0,
        ticks: 0,
        once: false,
        music: 0,
        wait: 0,
        step: 0,
        duration: 0,
        borrowed: 4,
        notes: [0; 4],
        paused: false,
        voice: 0,
    };

    fn play(&mut self, track: u16, once: bool, out: &mut impl Output) {
        self.track = track;
        self.music = track;
        self.wait = 0;
        self.once = once;
        self.notes = [0; 4];
        for i in 0..4 {
            if i != self.borrowed {
                cut(out, i)
            }
        }
    }
    /// Apply the destination policy and the source override as one command.
    /// Ties between simultaneous effects prefer object, arrival, departure.
    pub fn dispatch(
        &mut self,
        data: &[u8],
        object: Cue,
        enter: Option<Cue>,
        leave: u16,
        out: &mut impl Output,
    ) -> u16 {
        let mut command = object;
        let mut chosen = object.effect;
        if let Some(room) = enter {
            self.base = match room.action {
                0 if self.once => self.base,
                0 => self.track,
                3 => 0,
                _ => room.track,
            };
            if command.action == 0 {
                command = room;
                if self.once && room.action == 0 {
                    command.action = 4
                }
            }
            for id in [room.effect, leave] {
                if priority(data, id) > priority(data, chosen) {
                    chosen = id
                }
            }
        }
        match command.action {
            0 => {}
            1 if self.track == command.track && !self.once => {}
            3 => self.play(0, false, out),
            4 => self.play(self.base, false, out),
            action => self.play(command.track, action == 5, out),
        }
        if chosen == 0 || priority(data, chosen) < priority(data, self.effect) {
            return 0;
        }
        self.release(data, out);
        self.effect = chosen;
        self.step = chosen + 1;
        self.duration = 0;
        chosen
    }
    fn release(&mut self, data: &[u8], out: &mut impl Output) {
        if self.borrowed < 4 {
            note(data, self.notes[self.borrowed as usize], self.borrowed, out);
            self.borrowed = 4;
        }
    }
    pub fn pause(&mut self, data: &[u8], paused: bool, out: &mut impl Output) {
        if paused == self.paused {
            return;
        }
        self.paused = paused;
        for i in 0..4 {
            let addr = if paused {
                0
            } else if self.borrowed == i {
                self.voice
            } else {
                self.notes[i as usize]
            };
            note(data, addr, i, out)
        }
    }
    pub fn tick(&mut self, data: &[u8], out: &mut impl Output) {
        if self.paused {
            return;
        }
        self.ticks = self.ticks.wrapping_add(1);
        if self.music != 0 {
            if self.wait == 0 {
                if data[self.music as usize] == 0 {
                    if self.once {
                        self.play(self.base, false, out)
                    } else {
                        self.music = word(data, self.music as usize + 1)
                    }
                }
                if self.music != 0 {
                    let mut p = self.music as usize;
                    self.wait = data[p];
                    let mask = data[p + 1];
                    p += 2;
                    for i in 0..4 {
                        if mask & (1 << i) != 0 {
                            let addr = word(data, p);
                            self.notes[i as usize] = addr;
                            if self.borrowed != i {
                                note(data, addr, i, out)
                            }
                            p += 2;
                        }
                    }
                    self.music = p as u16;
                }
            }
            self.wait = self.wait.saturating_sub(1);
        }
        if self.effect != 0 {
            if self.duration == 0 {
                let p = self.step as usize;
                self.duration = data[p];
                if self.duration == 0 {
                    self.release(data, out);
                    self.effect = 0;
                    return;
                }
                let ch = data[p + 1];
                if self.borrowed != ch {
                    self.release(data, out)
                }
                self.borrowed = ch;
                self.voice = word(data, p + 2);
                if ch < 4 {
                    note(data, self.voice, ch, out)
                }
                self.step += 4;
            }
            self.duration -= 1;
        }
    }
}

fn cut(out: &mut impl Output, ch: u8) {
    out.write([0xff12, 0xff17, 0xff1a, 0xff21][ch as usize], 0);
}

fn note(data: &[u8], at: u16, ch: u8, out: &mut impl Output) {
    if at == 0 {
        return cut(out, ch);
    }
    let p = at as usize;
    let base = 0xff10 + ch as u16 * 5;
    if ch == 2 {
        cut(out, 2);
        let wave = &data[p + 5..p + 21];
        for (i, &sample) in wave.iter().enumerate() {
            out.write(0xff30 + i as u16, sample);
        }
    }
    // One bounds check for a complete register block. NR20/NR40 are unused.
    let regs = &data[p..p + 5];
    if ch == 0 || ch == 2 {
        out.write(base, regs[0]);
    }
    out.write(base + 1, regs[1]);
    out.write(base + 2, regs[2]);
    out.write(base + 3, regs[3]);
    out.write(base + 4, regs[4]);
}
