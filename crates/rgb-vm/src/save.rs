//! The pinned save format places script memory in the first tagged block.
use super::{Cartridge, Error, Stream, Vm, Word};

#[derive(Clone, Copy)]
pub struct SaveLayout {
    signature: [u8; 4],
    bytes: u16,
}

impl SaveLayout {
    pub(super) const UNCONFIGURED: Self = Self {
        signature: [0; 4],
        bytes: 0,
    };

    /// The signature and serialized state size come from the linked game.
    pub const fn new(signature: [u8; 4], bytes: u16) -> Option<Self> {
        if bytes < 9 || bytes > 8192 {
            return None;
        }
        Some(Self { signature, bytes })
    }

    fn slot(&self, slot: u8) -> Result<Option<(u8, u16)>, Error> {
        if self.bytes == 0 {
            return Err(Error::MissingSaveLayout);
        }
        let per_bank = 8192 / self.bytes;
        let slot = u16::from(slot);
        let bank = slot / per_bank;
        Ok((bank < 3).then_some((bank as u8, 0xa000 + (slot % per_bank) * self.bytes)))
    }
}

impl Vm {
    pub fn set_save_layout(&mut self, layout: SaveLayout) {
        self.save = layout;
    }

    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.engine"
    )]
    pub(super) fn save_step(
        &mut self,
        opcode: u8,
        stream: &mut Stream<'_, impl Cartridge>,
    ) -> Result<Option<(Word, u16)>, Error> {
        let slot = self.save.slot(stream.byte()?)?;
        if opcode == 0x2f {
            if let Some((bank, address)) = slot {
                self.select_ram(stream.cart, bank, 15)?;
                for a in address..address + 4 {
                    if !stream.cart.write_memory(a, 0) {
                        return Err(Error::UnmappedAddress(a));
                    }
                }
            }
            return Ok(None);
        }
        let count = stream.word()?;
        let source = (stream.word()? as i16).max(0) as u16;
        let dest = stream.word()? as i16;
        let result = self.variable(stream.word()? as i16)?;
        let Some((bank, address)) = slot else {
            return Ok(Some((result, 0)));
        };
        self.select_ram(stream.cart, bank, 15)?;
        for (i, byte) in self.save.signature.iter().enumerate() {
            let a = address + i as u16;
            if stream
                .cart
                .read_memory(a)
                .ok_or(Error::UnmappedAddress(a))?
                != *byte
            {
                return Ok(Some((result, 0)));
            }
        }
        if count != 0 {
            let dest = self.span(dest, count)?;
            let mut addr = address.wrapping_add(9).wrapping_add(source.wrapping_mul(2));
            for i in 0..count {
                let lo = stream
                    .cart
                    .read_memory(addr)
                    .ok_or(Error::UnmappedAddress(addr))?;
                addr = addr.wrapping_add(1);
                let hi = stream
                    .cart
                    .read_memory(addr)
                    .ok_or(Error::UnmappedAddress(addr))?;
                addr = addr.wrapping_add(1);
                self.store_word(dest.offset(i), u16::from_le_bytes([lo, hi]));
            }
        }
        Ok(Some((result, 1)))
    }
}
