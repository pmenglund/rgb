//! DMG and CGB palette storage, sparse inline updates and frame-driven fades.
use super::{Cartridge, Error, Stream, Vm};

#[repr(C)]
pub struct Palettes {
    pub background: [u8; 64],
    pub sprites: [u8; 64],
    pub dmg: [u8; 3],
    pub running: u8,
    pub speed_mask: u8,
    pub timer: u8,
    pub style: u8,
    frame: u8,
    out: bool,
    /// Set at boot when the platform detects a Super Game Boy.
    pub sgb: bool,
}
impl Palettes {
    pub const EMPTY: Self = Self {
        background: [0; 64],
        sprites: [0; 64],
        dmg: [0; 3],
        running: 0,
        speed_mask: 0,
        timer: 0,
        style: 0,
        frame: 0,
        out: false,
        sgb: false,
    };
}
fn reg(cart: &mut impl Cartridge, address: u16, value: u8) -> Result<(), Error> {
    if cart.write_memory(address, value) {
        Ok(())
    } else {
        Err(Error::UnmappedAddress(address))
    }
}
#[cfg_attr(
    all(feature = "native-sm83", target_arch = "sm83"),
    link_section = ".rgb.peripherals"
)]
fn color_bytes(
    cart: &mut impl Cartridge,
    sprites: bool,
    index: u8,
    bytes: &[u8],
) -> Result<(), Error> {
    let port = if sprites { 0xff6a } else { 0xff68 };
    reg(cart, port, 128 | index)?;
    for &b in bytes {
        reg(cart, port + 1, b)?;
    }
    Ok(())
}
impl Palettes {
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.peripherals"
    )]
    fn load(&mut self, s: &mut Stream<'_, impl Cartridge>) -> Result<(), Error> {
        let flags = s.byte()?;
        let mask = s.byte()?;
        let commit = flags & 1 != 0;
        let bg = flags & 2 != 0;
        let spr = flags & 4 != 0;
        for n in 0..8 {
            if mask & (1 << n) == 0 {
                continue;
            }
            let mut bytes = [0; 8];
            for b in &mut bytes {
                *b = s.byte()?;
            }
            let offset = n * 8;
            if s.cart.color_hardware() || n > 1 {
                let dest = if bg {
                    &mut self.background
                } else {
                    &mut self.sprites
                };
                dest[offset..offset + 8].copy_from_slice(&bytes);
            } else {
                let mut update = |slot: usize| -> Result<(), Error> {
                    self.dmg[slot] = bytes[0];
                    if commit {
                        reg(s.cart, 0xff47 + slot as u16, bytes[0])?;
                    }
                    Ok(())
                };
                if bg && n == 0 {
                    update(0)?;
                }
                if spr {
                    update(1 + n)?;
                }
            }
            if s.cart.color_hardware() && commit {
                if bg {
                    color_bytes(s.cart, false, offset as u8, &bytes)?;
                }
                if spr {
                    color_bytes(s.cart, true, offset as u8, &bytes)?;
                }
            }
        }
        if self.sgb && bg && commit {
            for (first, header) in [(4, 1), (6, 9)] {
                if mask & (3 << first) != 0 {
                    let mut packet = [0u8; 16];
                    packet[0] = header;
                    packet[1..9].copy_from_slice(&self.background[first * 8..first * 8 + 8]);
                    packet[9..15].copy_from_slice(&self.background[first * 8 + 10..first * 8 + 16]);
                    if !s.cart.sgb_packet(&packet) {
                        return Err(Error::UnmappedAddress(0xff00));
                    }
                }
            }
        }
        Ok(())
    }
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.peripherals"
    )]
    fn apply(&self, cart: &mut impl Cartridge) -> Result<(), Error> {
        if cart.color_hardware() {
            let mut bits = if self.style != 0 { 0x7fffu16 } else { 0u16 };
            for _ in 0..self.timer {
                bits = if self.style != 0 {
                    ((bits & !0x210) >> 1) & !0x210
                } else {
                    (bits << 1) | 0x421
                };
            }
            for (sprite, data) in [(false, &self.background), (true, &self.sprites)] {
                let port = if sprite { 0xff6a } else { 0xff68 };
                reg(cart, port, 128)?;
                for (i, &b) in data.iter().enumerate() {
                    let m = bits.to_le_bytes()[i & 1];
                    reg(cart, port + 1, if self.style != 0 { b & m } else { b | m })?;
                }
            }
        } else {
            for (i, &colors) in self.dmg.iter().enumerate() {
                let mut faded = 0u8;
                for pos in [0, 2, 4, 6] {
                    let c = (colors >> pos) & 3;
                    faded |= (if self.style != 0 {
                        (c + self.timer.min(4)).min(3)
                    } else {
                        c.saturating_sub(self.timer)
                    }) << pos;
                }
                reg(cart, 0xff47 + i as u16, faded)?;
            }
        }
        Ok(())
    }
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.peripherals"
    )]
    fn tick(&mut self, cart: &mut impl Cartridge) -> Result<(), Error> {
        if self.running != 0 {
            let frame = self.frame;
            self.frame = self.frame.wrapping_add(1);
            if frame & self.speed_mask == 0 {
                self.timer = if self.out {
                    (self.timer + 1).min(5)
                } else {
                    self.timer.saturating_sub(1)
                };
                self.running = u8::from(self.timer != if self.out { 5 } else { 0 });
                self.apply(cart)?;
            }
        }
        Ok(())
    }
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.peripherals"
    )]
    fn fade(&mut self, cart: &mut impl Cartridge, mode: u8) -> Result<(), Error> {
        let out = mode & 2 == 0;
        if self.timer != if out { 5 } else { 0 } {
            self.frame = 0;
            self.out = out;
            self.running = 1;
            self.timer = if out { 0 } else { 5 };
        }
        self.apply(cart)?;
        if mode & 1 != 0 {
            while self.running != 0 {
                if !cart.wait_vblank() {
                    return Err(Error::MissingFrameClock);
                }
                self.tick(cart)?;
            }
        }
        Ok(())
    }
}
impl Vm {
    pub fn palettes(&self) -> &Palettes {
        &self.palettes
    }
    pub fn palettes_mut(&mut self) -> &mut Palettes {
        &mut self.palettes
    }
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        inline(never),
        link_section = ".rgb.peripherals"
    )]
    fn palette_banked(&mut self, op: u8, s: &mut Stream<'_, impl Cartridge>) -> Result<(), Error> {
        if op == 0x7e {
            let start = s.address;
            let count = s.byte()? & 7;
            s.address = start;
            for _ in 0..count {
                let mut packet = [0u8; 16];
                for b in &mut packet {
                    *b = s.byte()?;
                }
                if !s.cart.sgb_packet(&packet) {
                    return Err(Error::UnmappedAddress(0xff00));
                }
            }
            Ok(())
        } else if op == 0x7c {
            self.palettes.load(s)
        } else {
            let mode = s.byte()?;
            self.palettes.fade(s.cart, mode)
        }
    }
    pub(super) fn palette_step(
        &mut self,
        op: u8,
        s: &mut Stream<'_, impl Cartridge>,
    ) -> Result<(), Error> {
        #[cfg(all(feature = "native-sm83", target_arch = "sm83"))]
        {
            let banks = s.cart.code_banks().ok_or(Error::UnavailableMapper)?;
            unsafe { banks.run(7, || self.palette_banked(op, s)) }
        }
        #[cfg(not(all(feature = "native-sm83", target_arch = "sm83")))]
        self.palette_banked(op, s)
    }
    /// Advance an asynchronous fade from the game's frame update.
    pub fn update_fade(&mut self, cart: &mut impl Cartridge) -> Result<(), Error> {
        #[cfg(all(feature = "native-sm83", target_arch = "sm83"))]
        {
            let banks = cart.code_banks().ok_or(Error::UnavailableMapper)?;
            unsafe { banks.run(7, || self.palettes.tick(cart)) }
        }
        #[cfg(not(all(feature = "native-sm83", target_arch = "sm83")))]
        self.palettes.tick(cart)
    }
}
