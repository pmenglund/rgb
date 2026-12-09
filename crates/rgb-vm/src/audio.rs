//! GBVM music commands and the four-channel sound effect stream.
use super::tracker::Tracker;
use super::{graphics::Far, Cartridge, Error, Stream, Vm};

#[repr(C)]
pub struct Audio {
    pub bank: u8,
    pub mute: u8,
    pub effective: u8,
    pub next: u16,
    pub current: u16,
    pub counter: u8,
    pub pause: u8,
    pub global: u8,
    pub priority: u8,
    pub sfx_bank: u8,
    pub sample: u16,
    pub skip: u8,
    pub tracker: Tracker,
}
impl Audio {
    pub const EMPTY: Self = Self {
        bank: 255,
        mute: 0,
        effective: 0,
        next: 0,
        current: 0,
        counter: 0,
        pause: 0,
        global: 0,
        priority: 0,
        sfx_bank: 255,
        sample: 0,
        skip: 0,
        tracker: Tracker::EMPTY,
    };
}
pub(super) fn write(c: &mut impl Cartridge, port: u16, byte: u8) -> Result<(), Error> {
    if c.write_memory(port, byte) {
        Ok(())
    } else {
        Err(Error::UnmappedAddress(port))
    }
}
pub(super) fn read(c: &mut impl Cartridge, port: u16) -> Result<u8, Error> {
    c.read_memory(port).ok_or(Error::UnmappedAddress(port))
}
#[cfg_attr(
    all(feature = "native-sm83", target_arch = "sm83"),
    link_section = ".rgb.audio"
)]
fn cut(c: &mut impl Cartridge, mask: u8) -> Result<(), Error> {
    for ch in 0..4 {
        if mask & (1 << ch) != 0 {
            let env = 0xff12 + 5 * ch;
            write(c, env, 0)?;
            if ch != 2 {
                write(c, env + 2, 0xc0)?;
            }
        }
    }
    write(c, 0xff25, 255)
}
impl Audio {
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.audio"
    )]
    fn play_sfx(
        &mut self,
        c: &mut impl Cartridge,
        bank: u8,
        data: u16,
        mask: u8,
        priority: u8,
    ) -> Result<(), Error> {
        if priority >= self.priority {
            cut(c, self.mute)?;
            self.priority = priority;
            self.mute = mask;
            self.sample = data;
            self.skip = 0;
            self.sfx_bank = bank;
        }
        Ok(())
    }
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.audio"
    )]
    fn effect_frame(&mut self, c: &mut impl Cartridge) -> Result<bool, Error> {
        if self.sample == 0 {
            return Ok(false);
        }
        if self.skip != 0 {
            self.skip -= 1;
            return Ok(true);
        }
        let mut s = Stream {
            cart: c,
            bank: self.sfx_bank,
            address: self.sample,
        };
        let header = s.byte()?;
        self.skip = header >> 4;
        for _ in 0..header & 15 {
            let op = s.byte()?;
            let ch = op & 7;
            match ch {
                7 => {
                    self.sample = 0;
                    return Ok(false);
                }
                5 | 6 => {
                    let pan = read(s.cart, 0xff25)?;
                    write(s.cart, 0xff25, pan & 0xbb)?;
                    write(s.cart, 0xff1a, 0)?;
                    for i in 0..16 {
                        let b = s.byte()?;
                        write(s.cart, 0xff30 + i, b)?;
                    }
                    if op == 6 {
                        for (i, b) in [128, 254, 32, 0, 199].into_iter().enumerate() {
                            write(s.cart, 0xff1a + i as u16, b)?;
                        }
                    }
                    write(s.cart, 0xff25, pan)?;
                }
                _ => {
                    for i in 0..5 {
                        if op & (128 >> i) != 0 {
                            let b = s.byte()?;
                            write(s.cart, 0xff10 + 5 * u16::from(ch) + i, b)?;
                        }
                    }
                }
            }
        }
        self.sample = s.address;
        Ok(true)
    }
}
impl Vm {
    pub fn audio(&self) -> &Audio {
        &self.audio
    }
    pub fn audio_mut(&mut self) -> &mut Audio {
        &mut self.audio
    }
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        inline(never),
        link_section = ".rgb.audio"
    )]
    fn audio_banked(&mut self, op: u8, s: &mut Stream<'_, impl Cartridge>) -> Result<(), Error> {
        let a = &mut self.audio;
        match op {
            0x60 => {
                let address = s.word()?;
                let bank = s.byte()?;
                a.global = 0;
                a.effective = a.mute;
                a.tracker.muted = a.effective;
                if a.bank != bank || a.current != address {
                    a.current = address;
                    a.next = address;
                    a.bank = bank;
                }
            }
            0x61 => {
                a.bank = 255;
                cut(s.cart, 15)?;
            }
            0x62 => {
                a.global = s.byte()?;
                cut(s.cart, a.global)?;
                a.effective = a.global | a.mute;
                a.tracker.muted = a.effective;
            }
            0x66 => {
                let priority = s.byte()?;
                let mask = s.byte()?;
                let ptr = s.word()?;
                let bank = s.byte()?;
                a.play_sfx(s.cart, bank, ptr, mask, priority)?;
            }
            0x67 => {
                let _row = s.byte()?;
                a.tracker.set_position(s.byte()?);
            }
            _ => return Err(Error::UnsupportedOpcode(op)),
        }
        Ok(())
    }
    pub(super) fn audio_step(
        &mut self,
        op: u8,
        s: &mut Stream<'_, impl Cartridge>,
    ) -> Result<(), Error> {
        #[cfg(all(feature = "native-sm83", target_arch = "sm83"))]
        {
            let banks = s.cart.code_banks().ok_or(Error::UnavailableMapper)?;
            unsafe { banks.run(10, || self.audio_banked(op, s)) }
        }
        #[cfg(not(all(feature = "native-sm83", target_arch = "sm83")))]
        self.audio_banked(op, s)
    }
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        inline(never),
        link_section = ".rgb.audio"
    )]
    pub(super) fn text_sound_banked(&mut self, cart: &mut impl Cartridge) -> Result<(), Error> {
        self.audio.play_sfx(
            cart,
            self.ui.sound_bank,
            self.ui.sound_address,
            self.ui.sound_mask,
            4,
        )
    }
    pub(super) fn text_sound(&mut self, cart: &mut impl Cartridge) -> Result<(), Error> {
        #[cfg(all(feature = "native-sm83", target_arch = "sm83"))]
        {
            let banks = cart.code_banks().ok_or(Error::UnavailableMapper)?;
            unsafe { banks.run(10, || self.text_sound_banked(cart)) }
        }
        #[cfg(not(all(feature = "native-sm83", target_arch = "sm83")))]
        self.text_sound_banked(cart)
    }
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        inline(never),
        link_section = ".rgb.audio"
    )]
    fn audio_tick_banked(&mut self, c: &mut impl Cartridge) -> Result<(), Error> {
        let a = &mut self.audio;
        if a.sfx_bank != 255 {
            if a.effective != a.global | a.mute {
                a.effective = a.global | a.mute;
                a.tracker.muted = a.effective;
            }
            if !a.effect_frame(c)? {
                a.effective = a.global;
                a.tracker.muted = a.global;
                a.tracker.wave = 100;
                a.mute = 0;
                a.priority = 0;
                a.sfx_bank = 255;
            }
        }
        if a.pause != 0 || a.bank == 255 {
            return Ok(());
        }
        a.counter = a.counter.wrapping_add(1);
        if a.counter & 3 != 0 {
            return Ok(());
        }
        if a.next != 0 {
            cut(c, 15)?;
            let song = Far {
                bank: a.bank,
                address: a.next,
            };
            a.tracker.start(c, song)?;
            a.next = 0;
        } else {
            a.tracker.tick(c, a.bank, &mut self.events)?;
        }
        Ok(())
    }
    /// Clock the sound driver at the GBVM timer rate (256 Hz).
    pub fn update_audio(&mut self, c: &mut impl Cartridge) -> Result<(), Error> {
        #[cfg(all(feature = "native-sm83", target_arch = "sm83"))]
        {
            let banks = c.code_banks().ok_or(Error::UnavailableMapper)?;
            unsafe { banks.run(10, || self.audio_tick_banked(c)) }
        }
        #[cfg(not(all(feature = "native-sm83", target_arch = "sm83")))]
        self.audio_tick_banked(c)
    }
}
