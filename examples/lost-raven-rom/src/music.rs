//! Original score for The Lost Raven. One tick per video frame. All pattern
//! data lives with the program so map bank changes cannot interrupt the music.
use super::put;

// Pulse periods rounded from 2048 - 131072 / Hz. The wave channel plays the
// same value an octave lower. A zero in the score lets an envelope decay.
const C3: u16 = 1046;
const D3: u16 = 1155;
const E3: u16 = 1253;
const F3: u16 = 1297;
const G3: u16 = 1379;
const A3: u16 = 1452;
const B3: u16 = 1517;
const C4: u16 = 1547;
const D4: u16 = 1602;
const E4: u16 = 1650;
const F4: u16 = 1673;
const G4: u16 = 1714;
const A4: u16 = 1750;
const B4: u16 = 1783;
const C5: u16 = 1798;
const D5: u16 = 1825;
const E5: u16 = 1849;
const F5: u16 = 1860;
const G5: u16 = 1881;
const A5: u16 = 1899;
const B5: u16 = 1915;
const C6: u16 = 1923;
const D6: u16 = 1936;
const F6: u16 = 1954;

// Eight lead steps, two bass notes, two accents on the second pulse.
// The first bar of each theme is Huginn's call. Leave the last beats open.
type Bar = [u16; 12];
#[rustfmt::skip]
static THEMES: [[Bar; 8]; 4] = [
    [ // Midgard · Saltwake
        [D5,  0, A5,  0, G5,  0,  0,  0,  D3, A3,  F5,  0],
        [D4, A4,  0, C5, D5,  0, A4, F4,  D3, A3,  F5, C6],
        [G4,  0, B4, D5, E5, D5,  0, B4,  G3, D4,  D5, G5],
        [C5,  0, A4,  0, G4, E4, F4, G4,  C3, G3,  E5, C5],
        [A4, D5,  0, F5, E5,  0, C5, A4,  F3, C4,  A5, G5],
        [D5, C5, A4, F4, D4,  0,  0,  0,  D3, A3,  F5, A4],
        [F5, E5,  0, D5, A5,  0, G5, E5,  D3, F3,  A5, C6],
        [B4, D5, E5, G5, D5, B4, A4,  0,  G3, A3,  G5, E5],
    ],
    [ // Jötunheim · Under blue ice
        [D5,  0, A5,  0, G5,  0,  0,  0,  D3,  0,  A5,  0],
        [D4,  0,  0, A4,  0,  0, E4,  0,  D3, A3,  D5, E5],
        [F4,  0, E4,  0, C4,  0,  0, G4,  F3, C3,  C6, G5],
        [A4,  0,  0,  0, E5,  0, D5,  0,  A3, E3,  E5, A5],
        [G4,  0, D5, C5,  0,  0, A4,  0,  G3, D3,  D6, C6],
        [F4, E4,  0,  0, D4,  0,  0,  0,  A3, D3,  A5, D5],
        [C5,  0,  0, G4,  0, D5, E5,  0,  C3, G3,  G5, C6],
        [F5,  0, E5,  0,  0, C5,  0,  0,  F3, E3,  A5, G5],
    ],
    [ // Asgard · Seven colors
        [D5,  0, A5,  0, G5,  0,  0,  0,  D3, G3,  D6,  0],
        [G4, B4, D5,  0, E5, G5,  0, D5,  G3, D4,  G5, B5],
        [A4, C5, E5, G5, A5,  0, E5, C5,  A3, E4,  C6, C6],
        [B4,  0, D5, G5, D5, E5, G5, B5,  G3, B3,  G5, D6],
        [C6,  0, G5, E5, C5,  0, D5, E5,  C4, G3,  E5, A5],
        [G5, E5, D5, B4, G4,  0,  0,  0,  D4, G3,  B5, D5],
        [E5, G5, B5,  0, A5, G5, E5, D5,  E3, B3,  B5, C6],
        [C5, E5,  0, G5, A5,  0, B5, A5,  C3, D3,  C6, D6],
    ],
    [ // Title · One empty perch
        [D5,  0, A5,  0, G5,  0,  0,  0,  D3,  0,   0,  0],
        [D4,  0, F4, A4,  0,  0, C5,  0,  D3, A3,   0,  0],
        [G4,  0,  0,  0, B4,  0, D5,  0,  G3, D4,   0,  0],
        [F5,  0, E5,  0, C5,  0, A4,  0,  F3, C4,   0,  0],
        [E4,  0, G4,  0, C5,  0,  0, G4,  C3, G3,   0,  0],
        [F4,  0, D4,  0,  0,  0,  0,  0,  D3,  0,   0,  0],
        [A4,  0, D5,  0, F5,  0, E5,  0,  F3, A3,   0,  0],
        [C5,  0, E5,  0, G5,  0,  0,  0,  C3, E3,   0,  0],
    ],
];

static FORM: [u8; 16] = [0, 1, 2, 3, 1, 4, 2, 5, 0, 6, 7, 4, 6, 3, 7, 5];
static TEMPO: [u8; 4] = [12, 16, 10, 15];
static ENVELOPE: [u8; 4] = [0x91, 0x82, 0x91, 0x72];
static DRUMS: [[u8; 8]; 4] = [
    [0x65, 0, 0x32, 0, 0x54, 0, 0x32, 0],
    [0x73, 0, 0, 0, 0x65, 0, 0, 0],
    [0x64, 0, 0x33, 0x22, 0x54, 0, 0x33, 0x22],
    [0; 8],
];

// Each cue spans two bars of 12 frames per step. The final cadence is the
// only time a second raven answers the three notes that opened the game.
#[rustfmt::skip]
static CUES: [[Bar; 2]; 4] = [
    [
        [D5, A4, D5, F5, A5,  0, G5, A5,  D3, F3,  F5, C6],
        [C6, A5, F5, G5, D6,  0,  0,  0,  C4, D4,  E5, A5],
    ],
    [
        [A4,  0, D5,  0, F5, E5, D5,  0,  F3, C4,  C6, A5],
        [G4, D5, G5,  0, A5,  0,  0,  0,  G3, D4,  B5, D6],
    ],
    [
        [D5,  0, A5,  0, G5,  0,  0,  0,  D3,  0,   0,  0],
        [E5,  0, F5,  0, D5,  0,  0,  0,  C4, D4,  A5, F5],
    ],
    [
        [D5,  0, A4,  0, G4,  0,  0,  0,  D3, G3,   0,  0],
        [F4,  0, E4,  0, D4,  0,  0,  0,  A3, D3,   0,  0],
    ],
];

fn second_pulse(period: u16, envelope: u8) {
    put(0xff17, envelope);
    put(0xff18, period as u8);
    put(0xff19, (period >> 8) as u8 | 0x80);
}

fn noise(color: u8, envelope: u8) {
    put(0xff21, envelope);
    put(0xff22, color);
    put(0xff23, 0x80);
}

pub struct Music {
    theme: u8,
    step: u8,
    wait: u8,
    requested: u8,
    layers: u8,
    chime: u8,
    effect: u8,
    cue: bool,
    paused: bool,
}

impl Music {
    pub fn new() -> Self {
        Self {
            theme: 0,
            step: 0,
            wait: 0,
            requested: 0,
            layers: 0,
            chime: 0,
            effect: 0,
            cue: false,
            paused: false,
        }
    }

    pub fn start(&mut self, realm: u8) {
        *self = Self::new();
        self.theme = realm & 3;
        put(0xff26, 0);
        put(0xff26, 0x80);
        put(0xff24, 0x77);
        put(0xff25, 0xff);
        put(0xff11, if realm == 1 { 0x80 } else { 0x40 });
        put(0xff16, 0);
        // Load a soft triangle for the bass while the wave DAC is disabled.
        let wave = [
            0x88, 0xab, 0xcd, 0xee, 0xff, 0xed, 0xcb, 0xa9, 0x87, 0x65, 0x43, 0x21, 0x00, 0x12,
            0x34, 0x67,
        ];
        for (i, &sample) in wave.iter().enumerate() {
            put(0xff30 + i as u16, sample);
        }
        put(0xff1a, 0x80);
        put(0xff1c, 0x40);
    }

    pub fn pickup(&mut self, count: u8) {
        self.requested = count;
        self.chime = 13;
        second_pulse(A5, 0xa1);
    }

    pub fn cast(&mut self) {
        if self.effect == 0 {
            noise(0x2b, 0x51);
            self.effect = 6;
        }
    }

    pub fn hurt(&mut self) {
        noise(0x64, 0x92);
        self.effect = 18;
    }

    pub fn finish(&mut self, realm: u8) {
        self.start(realm);
        self.cue = true;
    }

    pub fn game_over(&mut self) {
        self.finish(3);
    }

    pub fn pause(&mut self, paused: bool) {
        self.paused = paused;
        put(0xff25, if paused { 0 } else { 0xff });
    }

    pub fn tick(&mut self) {
        if self.paused || (self.cue && self.step == 16 && self.wait == 0) {
            return;
        }
        if self.chime != 0 {
            self.chime -= 1;
            match self.chime {
                9 => second_pulse(D6, 0xa1),
                5 => second_pulse(F6, 0x82),
                _ => (),
            }
        }
        self.effect = self.effect.saturating_sub(1);
        if self.wait != 0 {
            self.wait -= 1;
            return;
        }

        let theme = (self.theme & 3) as usize;
        let beat = (self.step & 7) as usize;
        let phrase = (self.step >> 3) as usize;
        let bar = if self.cue {
            self.wait = 11;
            &CUES[theme][phrase & 1]
        } else {
            self.wait = TEMPO[theme] - 1;
            &THEMES[theme][(FORM[phrase & 15] & 7) as usize]
        };
        if beat == 0 {
            self.layers = self.requested;
        }
        let note = bar[beat];
        if note != 0 {
            put(0xff12, if self.cue { 0x93 } else { ENVELOPE[theme] });
            put(0xff13, note as u8);
            put(0xff14, (note >> 8) as u8 | 0x80);
        }
        if beat & 3 == 0 {
            let bass = bar[8 + (beat >> 2)];
            if bass != 0 {
                put(0xff1b, 96);
                put(0xff1d, bass as u8);
                put(0xff1e, (bass >> 8) as u8 | 0xc0);
            }
        }
        if self.layers != 0 && self.effect == 0 {
            let drum = DRUMS[theme][beat];
            if drum != 0 {
                noise(drum, if beat & 3 == 0 { 0x61 } else { 0x31 });
            }
        }
        if (self.layers == 2 || self.cue) && self.chime == 0 {
            let offset = if self.cue { 0 } else { 1 };
            if beat & 3 == offset {
                let accent = bar[10 + (beat >> 2)];
                if accent != 0 {
                    second_pulse(accent, if theme == 1 { 0x53 } else { 0x62 });
                }
            }
        }
        self.step = self.step.wrapping_add(1) & 127;
    }
}
