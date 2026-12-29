//! Register-driven audio. See docs/initiatives/the-lost-raven/pocket/plan.md
//! for the Pan Docs pin, supported behavior and fidelity limits.
use std::collections::VecDeque;

pub const AUDIO_HZ: u32 = 48_000;
const CLOCK: u32 = 4_194_304;
pub const AUDIO_QUEUE_FRAMES: usize = 4096;
const DUTY: [u8; 4] = [0x80, 0x81, 0xe1, 0x7e];
const READ_MASK: [u8; 20] = [
    0x80, 0x3f, 0x00, 0xff, 0xbf, // NR10–14
    0xff, 0x3f, 0x00, 0xff, 0xbf, // NR21–24
    0x7f, 0xff, 0x9f, 0xff, 0xbf, // NR30–34
    0xff, 0xff, 0x00, 0x00, 0xbf, // NR41–44
];

#[derive(Default, Copy, Clone)]
struct Voice {
    reg: [u8; 5],
    enabled: bool,
    length: u16,
    deadline: u32,
    position: u8,
    volume: u8,
    envelope: u8,
}

impl Voice {
    fn frequency(&self) -> u16 {
        u16::from_le_bytes([self.reg[3], self.reg[4] & 7])
    }

    fn period(&self, index: usize) -> u32 {
        match index {
            2 => 2 * u32::from(2048 - self.frequency()),
            3 => {
                let polynomial = self.reg[3];
                (16 * u32::from(polynomial & 7)).max(8) << (polynomial >> 4)
            }
            _ => 4 * u32::from(2048 - self.frequency()),
        }
    }

    fn dac(&self, index: usize) -> bool {
        match index {
            2 => self.reg[0] & 0x80 != 0,
            _ => self.reg[2] & 0xf8 != 0,
        }
    }

    fn clock_length(&mut self) {
        if self.reg[4] & 0x40 != 0 && self.length > 0 {
            self.length -= 1;
            if self.length == 0 {
                self.enabled = false;
            }
        }
    }

    fn clock_envelope(&mut self) {
        if self.envelope != 0 {
            self.envelope -= 1;
            if self.envelope == 0 {
                self.envelope = self.reg[2] & 7;
                self.volume = if self.reg[2] & 8 != 0 {
                    (self.volume + 1).min(15)
                } else {
                    self.volume.saturating_sub(1)
                };
            }
        }
    }
}

#[derive(Default)]
struct Sweep {
    shadow: u16,
    timer: u8,
    subtracted: bool,
}

impl Sweep {
    fn next(&mut self, pulse: &mut Voice) -> u16 {
        let delta = self.shadow >> (pulse.reg[0] & 7);
        if pulse.reg[0] & 8 != 0 {
            self.subtracted = true;
            self.shadow - delta
        } else {
            let new = self.shadow + delta;
            if new > 2047 {
                pulse.enabled = false;
            }
            new
        }
    }

    fn trigger(&mut self, pulse: &mut Voice) {
        self.subtracted = false;
        self.shadow = pulse.frequency();
        let pace = (pulse.reg[0] >> 4) & 7;
        let shift = pulse.reg[0] & 7;
        self.timer = if pace == 0 && shift != 0 { 8 } else { pace };
        if shift != 0 {
            self.next(pulse);
        }
    }

    fn clock(&mut self, pulse: &mut Voice) {
        if self.timer == 0 || !pulse.enabled {
            return;
        }
        self.timer -= 1;
        if self.timer == 0 {
            let pace = (pulse.reg[0] >> 4) & 7;
            self.timer = if pace == 0 { 8 } else { pace };
            if pace != 0 {
                let new = self.next(pulse);
                if pulse.enabled && pulse.reg[0] & 7 != 0 {
                    self.shadow = new;
                    pulse.reg[3] = new as u8;
                    pulse.reg[4] = (pulse.reg[4] & 0xf8) | (new >> 8) as u8;
                    self.next(pulse); // The second calculation checks overflow only.
                }
            }
        }
    }
}

/// Offline Studio audition using the same oscillator clock and PCM mixer as a DMG.
pub struct AudioPreview(Apu);

impl Default for AudioPreview {
    fn default() -> Self {
        Self(Apu::new(false))
    }
}
impl AudioPreview {
    pub fn write(&mut self, address: u16, value: u8) {
        self.0.write(address, value)
    }
    /// Reconstruct oscillator, envelope and DC filter state without queuing
    /// PCM. Jump between mixer deadlines on the same four-dot grid as tick().
    pub fn seek_tick(&mut self) {
        let apu = &mut self.0;
        for _ in 0..8 {
            let mut remaining = 8192;
            while remaining > 0 {
                let dots = remaining.min(4 * (CLOCK - apu.phase).div_ceil(4 * AUDIO_HZ));
                remaining -= dots;
                apu.oscillator_dots += dots;
                if apu.oscillator_dots >= apu.next_edge {
                    apu.advance_oscillators();
                }
                apu.phase += dots * AUDIO_HZ;
                if apu.phase >= CLOCK {
                    apu.phase -= CLOCK;
                    apu.mix();
                }
            }
            apu.sequence();
        }
    }
    /// Exactly one 64 Hz music tick at 48 kHz, interleaved stereo.
    pub fn render_tick(&mut self, samples: &mut [i16; 1500]) {
        for _ in 0..8 {
            for _ in 0..2048 {
                self.0.tick(4)
            }
            self.0.sequence();
        }
        let n = self.0.drain(samples);
        debug_assert_eq!(n, samples.len());
    }
}

pub(crate) struct Apu {
    cgb: bool,
    on: bool,
    voices: [Voice; 4],
    sweep: Sweep,
    sequence: u8,
    wave: [u8; 16],
    wave_sample: u8,
    noise: u16,
    volume: u8,
    routing: u8,
    phase: u32,
    oscillator_dots: u32,
    next_edge: u32,
    dc: [i32; 2],
    samples: VecDeque<[i16; 2]>,
}

impl Apu {
    pub fn new(cgb: bool) -> Self {
        // The boot chime has decayed, but channel 1 still reports active.
        let mut voices = [Voice::default(); 4];
        voices[0].reg = [0, 0x80, 0xf3, 0, 0];
        voices[0].enabled = true;
        voices[0].deadline = voices[0].period(0);
        Self {
            cgb,
            on: true,
            voices,
            sweep: Sweep::default(),
            sequence: 0,
            wave: [0; 16],
            wave_sample: 0,
            noise: 0,
            volume: 0x77,
            routing: 0xf3,
            phase: 0,
            oscillator_dots: 0,
            next_edge: voices[0].deadline,
            dc: [0; 2],
            samples: VecDeque::with_capacity(AUDIO_QUEUE_FRAMES),
        }
    }

    fn wave_index(&self, addr: u16) -> Option<usize> {
        let ch = &self.voices[2];
        if ch.enabled {
            // The playing channel owns the wave RAM bus.
            (self.cgb || ch.deadline - self.oscillator_dots == ch.period(2))
                .then_some((ch.position / 2) as usize)
        } else {
            Some((addr & 15) as usize)
        }
    }

    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            0xff10..=0xff23 => {
                let offset = (addr - 0xff10) as usize;
                self.voices[offset / 5].reg[offset % 5] | READ_MASK[offset]
            }
            0xff24 => self.volume,
            0xff25 => self.routing,
            0xff26 => self
                .voices
                .iter()
                .enumerate()
                .fold(if self.on { 0xf0 } else { 0x70 }, |status, (i, voice)| {
                    status | (u8::from(voice.enabled) << i)
                }),
            0xff30..=0xff3f => self.wave_index(addr).map_or(0xff, |i| self.wave[i]),
            0xff76 if self.cgb => self.digital(0) | self.digital(1) << 4,
            0xff77 if self.cgb => self.digital(2) | self.digital(3) << 4,
            _ => 0xff,
        }
    }

    pub fn write(&mut self, addr: u16, value: u8) {
        match addr {
            0xff30..=0xff3f => {
                if let Some(i) = self.wave_index(addr) {
                    self.wave[i] = value;
                }
            }
            0xff26 => {
                if self.on && value & 0x80 == 0 {
                    for voice in &mut self.voices {
                        let length = if self.cgb { 0 } else { voice.length };
                        *voice = Voice {
                            length,
                            ..Voice::default()
                        };
                    }
                    self.sweep = Sweep::default();
                    self.sequence = 0;
                    self.wave_sample = 0;
                    self.volume = 0;
                    self.routing = 0;
                    self.dc = [0; 2];
                }
                self.on = value & 0x80 != 0;
            }
            0xff10..=0xff23 => {
                let offset = (addr - 0xff10) as usize;
                self.write_voice(offset / 5, offset % 5, value);
            }
            0xff24 if self.on => self.volume = value,
            0xff25 if self.on => self.routing = value,
            _ => {}
        }
    }

    fn write_voice(&mut self, index: usize, reg: usize, value: u8) {
        let v = &mut self.voices[index];
        let max_length = if index == 2 { 256 } else { 64 };
        if reg == 1 && (self.on || !self.cgb) {
            v.length = max_length - (u16::from(value) & (max_length - 1));
        }
        if !self.on {
            return;
        }
        let old = v.reg[reg];
        v.reg[reg] = value;
        if !v.dac(index) || (index == 0 && reg == 0 && value & 8 == 0 && self.sweep.subtracted) {
            v.enabled = false;
        }
        if reg != 4 {
            return;
        }
        // Enabling length between the regular length ticks can cost a tick.
        let extra = self.sequence & 1 != 0 && value & 0x40 != 0;
        if extra && old & 0x40 == 0 {
            v.clock_length();
        }
        if value & 0x80 == 0 {
            return;
        }
        v.enabled = v.dac(index);
        if v.length == 0 {
            v.length = max_length - u16::from(extra);
        }
        // Deadlines share the last oscillator update as their time origin.
        // Retriggering can move the next edge earlier, even between samples.
        v.deadline = self.oscillator_dots + v.period(index);
        self.next_edge = self.next_edge.min(v.deadline);
        if index == 2 {
            v.position = 0; // The previous sample continues until the next fetch.
        } else {
            v.volume = v.reg[2] >> 4;
            v.envelope = v.reg[2] & 7;
            if index == 0 {
                self.sweep.trigger(v);
            } else if index == 3 {
                self.noise = 0;
            }
        }
    }

    /// Falling DIV bit 4 (bit 5 in double speed), including DIV writes.
    pub fn sequence(&mut self) {
        if !self.on {
            return;
        }
        if self.sequence & 1 == 0 {
            for v in &mut self.voices {
                v.clock_length();
            }
        }
        if self.sequence & 3 == 2 {
            self.sweep.clock(&mut self.voices[0]);
        }
        if self.sequence == 7 {
            for i in [0, 1, 3] {
                self.voices[i].clock_envelope();
            }
        }
        self.sequence = (self.sequence + 1) & 7;
    }

    /// Oscillator time is measured in LCD dots even when the CPU runs twice as fast.
    #[inline]
    pub fn tick(&mut self, dots: u32) {
        self.oscillator_dots += dots;
        if self.oscillator_dots >= self.next_edge {
            self.advance_oscillators();
        }
        self.phase += dots * AUDIO_HZ;
        if self.phase >= CLOCK {
            self.phase -= CLOCK;
            self.emit_sample();
        }
    }

    // Keep mixing and queue management out of the per-cycle clock path.
    #[inline(never)]
    fn emit_sample(&mut self) {
        if self.samples.len() == AUDIO_QUEUE_FRAMES {
            self.samples.pop_front();
        }
        let sample = self.mix();
        self.samples.push_back(sample);
    }

    #[inline(never)]
    fn advance_oscillators(&mut self) {
        let dots = std::mem::take(&mut self.oscillator_dots);
        // Bound elapsed time even when every channel is silent.
        self.next_edge = CLOCK;
        for (i, v) in self.voices.iter_mut().enumerate() {
            if !v.enabled {
                continue;
            }
            if v.deadline <= dots {
                let period = v.period(i);
                while v.deadline <= dots {
                    v.deadline += period;
                    match i {
                        2 => {
                            v.position = (v.position + 1) & 31;
                            let byte = self.wave[(v.position / 2) as usize];
                            self.wave_sample = if v.position & 1 == 0 {
                                byte >> 4
                            } else {
                                byte & 15
                            };
                        }
                        3 if v.reg[3] < 0xe0 => {
                            let feedback = !(self.noise ^ (self.noise >> 1)) & 1;
                            self.noise = (self.noise >> 1) | feedback << 14;
                            if v.reg[3] & 8 != 0 {
                                self.noise = (self.noise & !0x40) | feedback << 6;
                            }
                        }
                        3 => {}
                        _ => v.position = (v.position + 1) & 7,
                    }
                }
            }
            v.deadline -= dots;
            self.next_edge = self.next_edge.min(v.deadline);
        }
    }

    fn digital(&self, i: usize) -> u8 {
        let v = &self.voices[i];
        if !v.enabled {
            return 0;
        }
        match i {
            0 | 1 => v.volume * ((DUTY[(v.reg[1] >> 6) as usize] >> v.position) & 1),
            2 => match (v.reg[2] >> 5) & 3 {
                0 => 0,
                level => self.wave_sample >> (level - 1),
            },
            _ => v.volume * (self.noise as u8 & 1),
        }
    }

    fn mix(&mut self) -> [i16; 2] {
        let mut stereo = [0i32; 2];
        for i in 0..4 {
            let signal = i32::from(self.digital(i));
            if self.routing & (0x10 << i) != 0 {
                stereo[0] += signal;
            }
            if self.routing & (1 << i) != 0 {
                stereo[1] += signal;
            }
        }
        // A simple DC blocker models AC coupling. Maximum pre-filter magnitude
        // is 4 channels × 15 × 8 volume steps × 60, within signed 16-bit PCM.
        std::array::from_fn(|side| {
            let gain = (self.volume >> (4 - 4 * side)) & 7;
            let value = stereo[side] * (1 + i32::from(gain)) * 60;
            let ac = (value << 15) - self.dc[side];
            self.dc[side] += ac >> 8;
            (ac / 32768) as i16
        })
    }

    pub fn drain(&mut self, samples: &mut [i16]) -> usize {
        let frames = (samples.len() / 2).min(self.samples.len());
        for (output, frame) in samples
            .chunks_exact_mut(2)
            .zip(self.samples.drain(..frames))
        {
            output.copy_from_slice(&frame);
        }
        frames * 2
    }

    pub fn discard(&mut self) {
        self.samples.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn advance(chip: &mut Apu, dots: u32) {
        assert_eq!(dots % 4, 0);
        for _ in 0..dots / 4 {
            chip.tick(4);
        }
    }

    fn pulse(chip: &mut Apu, channel: u16) {
        let base = 0xff10 + 5 * channel;
        chip.write(base + 1, 0x80);
        chip.write(base + 2, 0xf0);
        chip.write(base + 3, 0);
        chip.write(base + 4, 0x87); // 131072 / (2048 - 1792) = 512 Hz
    }

    #[test]
    fn oscillator_deadlines_match_clocking_every_cycle() {
        for cgb in [false, true] {
            let mut chip = Apu::new(cgb);
            let mut eager = Apu::new(cgb);
            for step in 0..4096 {
                for a in [&mut chip, &mut eager] {
                    match step % 512 {
                        0 => pulse(a, 0),
                        5 => {
                            a.write(0xff30, 0xad);
                            a.write(0xff31, 0x57);
                            a.write(0xff1a, 0x80);
                            a.write(0xff1c, 0x20);
                            a.write(0xff1d, 0xfb);
                            a.write(0xff1e, 0x87);
                        }
                        19 => a.write(0xff1d, 0xff), // Two wave edges per normal cycle.
                        65 => {
                            a.write(0xff21, 0xc0);
                            a.write(0xff22, 8);
                            a.write(0xff23, 0x80);
                        }
                        93 => a.write(0xff1a, 0),
                        151 => pulse(a, 1),
                        310 => a.write(0xff26, 0),
                        400 => {
                            a.write(0xff26, 0x80);
                            a.write(0xff24, 0x77);
                            a.write(0xff25, 0xff);
                        }
                        _ => {}
                    }
                    if step % 157 == 0 {
                        a.sequence();
                    }
                }
                let dots = if cgb && step % 7 == 0 { 2 } else { 4 };
                eager.next_edge = 0;
                eager.tick(dots);
                chip.tick(dots);
                for address in [0xff26, 0xff30, 0xff31, 0xff76, 0xff77] {
                    assert_eq!(chip.read(address), eager.read(address), "step {step}");
                }
            }
            assert_eq!(chip.samples, eager.samples);
        }
    }

    #[test]
    fn power_masks_wave_storage_and_silent_clock() {
        let mut a = Apu::new(true);
        assert_eq!(a.read(0xff26), 0xf1);
        assert_eq!(a.read(0xff11), 0xbf);
        assert_eq!(a.read(0xff14), 0xbf);
        advance(&mut a, CLOCK / 16);
        let mut out = [1; 8192];
        assert_eq!(a.drain(&mut out), 6000);
        assert!(out[..6000].iter().all(|&x| x == 0));
        assert_eq!(out[6000], 1);
        pulse(&mut a, 1);
        a.write(0xff30, 0xab);
        a.write(0xff26, 0);
        a.write(0xff12, 0x77);
        a.write(0xff31, 0x12);
        assert_eq!(a.read(0xff26), 0x70);
        assert_eq!(a.read(0xff12), 0);
        assert_eq!(a.read(0xff25), 0);
        assert_eq!(a.read(0xff30), 0xab);
        assert_eq!(a.read(0xff31), 0x12);
        a.write(0xff26, 0xff);
        a.write(0xff14, 0x80); // DAC is disabled.
        assert_eq!(a.read(0xff26), 0xf0);
        assert_eq!(a.read(0xff15), 0xff);
        assert_eq!(a.read(0xff2b), 0xff);
    }

    #[test]
    fn both_pulses_have_correct_pitch_and_independent_stereo_routing() {
        for channel in 0..2 {
            let mut a = Apu::new(true);
            pulse(&mut a, channel);
            a.write(0xff25, if channel == 0 { 0x10 } else { 2 });
            advance(&mut a, CLOCK / 16);
            let mut out = [0; 6000];
            assert_eq!(a.drain(&mut out), 6000);
            let side = channel as usize;
            let signal: Vec<_> = out
                .chunks_exact(2)
                .map(|pair| {
                    assert_eq!(pair[1 - side], 0);
                    pair[side]
                })
                .collect();
            let edges = signal.windows(2).filter(|s| s[0] <= 0 && s[1] > 0).count();
            assert_eq!(edges, 32);
        }
    }

    #[test]
    fn envelope_length_and_sweep_use_separate_clocks() {
        let mut a = Apu::new(true);
        a.write(0xff17, 0x31);
        a.write(0xff19, 0x80);
        for _ in 0..7 {
            a.sequence();
        }
        assert_eq!(a.voices[1].volume, 3);
        a.sequence();
        assert_eq!(a.voices[1].volume, 2);

        a.write(0xff11, 63);
        a.write(0xff14, 0xc0);
        assert_eq!(a.read(0xff26) & 1, 1);
        a.sequence();
        assert_eq!(a.read(0xff26) & 1, 0);
        a.write(0xff10, 0x11);
        a.write(0xff13, 0);
        a.write(0xff14, 0x84); // 1024 -> 1536, then overflow on second check.
        a.sequence();
        a.sequence();
        assert_eq!(a.voices[0].frequency(), 1536);
        assert_eq!(a.read(0xff26) & 1, 0);
        a.write(0xff14, 0x87); // Overflow check on trigger.
        assert_eq!(a.read(0xff26) & 1, 0);
        a.write(0xff17, 0);
        assert_eq!(a.read(0xff26) & 2, 0);
    }

    #[test]
    fn wave_reads_nibbles_and_applies_level_then_wraps() {
        let mut a = Apu::new(true);
        a.write(0xff30, 0xad);
        a.write(0xff31, 0x57);
        a.write(0xff1a, 0x80);
        a.write(0xff1c, 0x20);
        a.write(0xff1d, 0xfe);
        a.write(0xff1e, 0x87);
        advance(&mut a, 4);
        assert_eq!(a.read(0xff77) & 15, 13);
        assert_eq!(a.read(0xff3f), 0xad);
        a.write(0xff1c, 0x40);
        advance(&mut a, 4);
        assert_eq!(a.read(0xff77) & 15, 2);
        advance(&mut a, 4 * 30);
        assert_eq!(a.read(0xff77) & 15, 5);
        a.write(0xff1a, 0);
        assert_eq!(a.read(0xff26) & 4, 0);
        assert_eq!(a.read(0xff3f), 0);
    }

    #[test]
    fn noise_width_changes_feedback_and_retrigger_resets_state() {
        for (config, width) in [(0, 15), (8, 7)] {
            let mut a = Apu::new(true);
            a.write(0xff21, 0xc0);
            a.write(0xff22, config);
            a.write(0xff23, 0x80);
            advance(&mut a, 8 * width - 4);
            assert_eq!(a.read(0xff77) >> 4, 0);
            advance(&mut a, 4);
            assert_eq!(a.read(0xff77) >> 4, 12);
            a.write(0xff23, 0x80);
            assert_eq!(a.noise, 0);
            a.write(0xff22, 0xe0);
            advance(&mut a, 136_000);
            assert_eq!(a.noise, 0);
        }
    }

    #[test]
    fn overflowing_queue_preserves_newest_complete_pairs_and_clock_fraction() {
        let mut a = Apu::new(true);
        pulse(&mut a, 0);
        advance(&mut a, CLOCK / 8);
        assert_eq!(a.samples.len(), AUDIO_QUEUE_FRAMES);
        assert_eq!(a.phase, 0);
        let mut out = [7; 3];
        assert_eq!(a.drain(&mut out[..1]), 0);
        assert_eq!(a.drain(&mut out), 2);
        assert_eq!(out[2], 7);
        assert_ne!(out[0], 0);
        a.discard();
        assert_eq!(a.drain(&mut out), 0);
    }
}
