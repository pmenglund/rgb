//! DMG and CGB ROM-only and 8- or 32-bank, RAM-less MBC5 cartridges.
use std::{fmt, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadError {
    ShortHeader,
    CgbOnly,
    UnsupportedMapper(u8),
    UnsupportedRam(u8),
    InvalidCapacity { code: u8, bytes: usize },
    HeaderChecksum,
    UnsupportedProfile,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ShortHeader => write!(f, "incomplete cartridge header"),
            Self::CgbOnly => write!(f, "CGB-only cartridge cannot run in DMG mode"),
            Self::UnsupportedMapper(id) => write!(f, "unsupported cartridge type {id:#04x}"),
            Self::UnsupportedRam(id) => write!(f, "unsupported RAM configuration {id:#04x}"),
            Self::InvalidCapacity { code, bytes } => write!(
                f,
                "unsupported ROM size code {code:#04x} or length {bytes} for mapper"
            ),
            Self::HeaderChecksum => write!(f, "invalid cartridge header checksum"),
            Self::UnsupportedProfile => write!(f, "unsupported startup profile for this cartridge"),
        }
    }
}
impl std::error::Error for LoadError {}

/// Upper bound for bounded ROM readers, independent of mapper validation.
pub const MAX_ROM_BYTES: usize = 512 * 1024;

#[derive(Clone)]
pub(crate) struct Cartridge {
    rom: Arc<[u8]>,
    mbc5: bool,
    pub cgb: bool,
    pub bank: u8,
}

impl Cartridge {
    pub fn new(rom: Vec<u8>, cgb: bool) -> Result<Self, LoadError> {
        if rom.len() < 0x150 {
            return Err(LoadError::ShortHeader);
        }
        if cgb && rom[0x143] & 0x80 == 0 {
            return Err(LoadError::UnsupportedProfile);
        }
        if !cgb && rom[0x143] & 0xc0 == 0xc0 {
            return Err(LoadError::CgbOnly);
        }
        let (mbc5, size_code, bytes) = match rom[0x147] {
            0 => (false, 0, 32768),
            0x19 if rom[0x148] == 4 => (true, 4, MAX_ROM_BYTES),
            0x19 => (true, 2, 131072),
            id => return Err(LoadError::UnsupportedMapper(id)),
        };
        if rom[0x148] != size_code || rom.len() != bytes {
            return Err(LoadError::InvalidCapacity {
                code: rom[0x148],
                bytes: rom.len(),
            });
        }
        if rom[0x149] != 0 {
            return Err(LoadError::UnsupportedRam(rom[0x149]));
        }
        let checksum = rom[0x134..=0x14c]
            .iter()
            .fold(0u8, |sum, b| sum.wrapping_sub(*b).wrapping_sub(1));
        if checksum != rom[0x14d] {
            return Err(LoadError::HeaderChecksum);
        }
        Ok(Self {
            rom: rom.into(),
            mbc5,
            cgb,
            bank: 1,
        })
    }

    fn index(&self, address: u16) -> usize {
        if address < 0x4000 {
            address as usize
        } else {
            self.bank as usize * 0x4000 + (address as usize & 0x3fff)
        }
    }

    pub fn read(&self, address: u16) -> u8 {
        self.rom[self.index(address)]
    }

    pub fn mapped_bank_tail(&self, address: u16) -> &[u8] {
        let start = self.index(address);
        &self.rom[start..(start | 0x3fff) + 1]
    }

    pub fn write(&mut self, address: u16, value: u8) {
        // Only the address lines present on the cartridge are wired.
        if self.mbc5 && (0x2000..=0x2fff).contains(&address) {
            self.bank = value & (self.rom.len() / 0x4000 - 1) as u8;
        }
    }
}
