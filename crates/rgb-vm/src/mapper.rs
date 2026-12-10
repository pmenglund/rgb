//! Cartridge RAM bank, rumble and MBC3 real-time clock instructions.
use super::{Cartridge, Error, Stream, Vm, Word};

impl Vm {
    pub fn ram_bank(&self) -> u8 {
        self.ram_bank
    }

    pub(super) fn select_ram(
        &mut self,
        cart: &mut impl Cartridge,
        value: u8,
        mask: u8,
    ) -> Result<(), Error> {
        let bank = (self.ram_bank & !mask) | (value & mask);
        if !cart.select_ram(bank) {
            return Err(Error::UnavailableMapper);
        }
        self.ram_bank = bank;
        Ok(())
    }

    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.engine"
    )]
    pub(super) fn mapper_step(
        &mut self,
        opcode: u8,
        stream: &mut Stream<'_, impl Cartridge>,
    ) -> Result<Option<(Word, u16)>, Error> {
        match opcode {
            0x78 => {
                if !stream.cart.latch_rtc() {
                    return Err(Error::UnavailableMapper);
                }
            }
            0x79 | 0x7a => {
                let register = 8 + (stream.byte()? & 3);
                let slot = self.variable(stream.word()? as i16)?;
                self.select_ram(stream.cart, register, 15)?;
                if opcode == 0x79 {
                    let mut value = u16::from(
                        stream
                            .cart
                            .read_ram_port()
                            .ok_or(Error::UnavailableMapper)?,
                    );
                    if register == 11 {
                        self.select_ram(stream.cart, 12, 15)?;
                        value |= u16::from(
                            stream
                                .cart
                                .read_ram_port()
                                .ok_or(Error::UnavailableMapper)?
                                & 1,
                        ) << 8;
                    }
                    return Ok(Some((slot, value)));
                }
                let value = self.read_word(slot);
                if !stream.cart.write_ram_port(value as u8) {
                    return Err(Error::UnavailableMapper);
                }
                if register == 11 {
                    self.select_ram(stream.cart, 12, 15)?;
                    let flags = stream
                        .cart
                        .read_ram_port()
                        .ok_or(Error::UnavailableMapper)?;
                    if !stream
                        .cart
                        .write_ram_port((flags & 14) | ((value >> 8) as u8 & 1))
                    {
                        return Err(Error::UnavailableMapper);
                    }
                }
            }
            0x7b => {
                let start = stream.byte()? != 0;
                self.select_ram(stream.cart, 12, 15)?;
                let flags = stream
                    .cart
                    .read_ram_port()
                    .ok_or(Error::UnavailableMapper)?;
                if !stream
                    .cart
                    .write_ram_port(if start { flags & !64 } else { flags | 64 })
                {
                    return Err(Error::UnavailableMapper);
                }
            }
            0x7f => {
                let flags = if stream.byte()? == 0 { 0 } else { 32 };
                self.select_ram(stream.cart, flags, 32)?;
            }
            _ => return Err(Error::UnsupportedOpcode(opcode)),
        }
        Ok(None)
    }
}
