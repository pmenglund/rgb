//! DMG and CGB ROM-only, RAM-less MBC5 and 32 KiB and Arcade battery profiles.
use std::{fmt, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadError {
    ShortHeader,
    CgbOnly,
    UnsupportedMapper(u8),
    UnsupportedRam(u8),
    InvalidCapacity { code: u8, bytes: usize },
    HeaderChecksum,
    GlobalChecksum,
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
            Self::GlobalChecksum => write!(f, "invalid cartridge global checksum"),
            Self::UnsupportedProfile => write!(f, "unsupported startup profile for this cartridge"),
        }
    }
}
impl std::error::Error for LoadError {}

/// Upper bound for bounded ROM readers, independent of mapper validation.
pub const MAX_ROM_BYTES: usize = 512 * 1024;

pub const SAVE_RAM_BYTES: usize = 8 * 1024;
static UNMAPPED_RAM: [u8; SAVE_RAM_BYTES] = [0xff; SAVE_RAM_BYTES];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveRamError {
    NoCartridgeRam,
    InvalidLength,
    AlreadyStarted,
}

impl fmt::Display for SaveRamError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NoCartridgeRam => "cartridge has no battery RAM",
            Self::InvalidLength => "battery RAM image must be 8192 bytes",
            Self::AlreadyStarted => "battery RAM import requires a fresh machine",
        })
    }
}

impl std::error::Error for SaveRamError {}

#[derive(Clone)]
struct BatteryRam {
    bytes: Arc<[u8; SAVE_RAM_BYTES]>,
    committed: Arc<[u8; SAVE_RAM_BYTES]>,
    generation: u64,
    enabled: bool,
    modified: bool,
}

impl BatteryRam {
    fn new(bytes: &[u8; SAVE_RAM_BYTES]) -> Self {
        let bytes = Arc::new(*bytes);
        Self {
            committed: bytes.clone(),
            bytes,
            generation: 0,
            enabled: false,
            modified: false,
        }
    }

    fn enable(&mut self, value: u8) {
        let enabled = value & 0x0f == 0x0a;
        if self.enabled && !enabled && self.modified {
            self.committed = self.bytes.clone();
            self.generation = self.generation.saturating_add(1);
            self.modified = false;
        }
        self.enabled = enabled;
    }

    fn write(&mut self, offset: usize, value: u8) {
        if self.enabled && self.bytes[offset] != value {
            Arc::make_mut(&mut self.bytes)[offset] = value;
            self.modified = true;
        }
    }
}

#[derive(Clone)]
pub(crate) struct Cartridge {
    rom: Arc<[u8]>,
    mbc5: bool,
    ram: Option<BatteryRam>,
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
        let battery = rom[0x147] == 0x1b;
        let (mbc5, size_code, bytes) = match rom[0x147] {
            0 => (false, 0, 32768),
            0x19 if rom[0x148] == 4 => (true, 4, MAX_ROM_BYTES),
            0x19 => (true, 2, 131072),
            0x1b if rom[0x148] <= 1 => (true, rom[0x148], 32768 << rom[0x148]),
            0x1b if cgb && rom[0x143] == 0xc0 => (true, 4, MAX_ROM_BYTES),
            0x1b => return Err(LoadError::UnsupportedProfile),
            id => return Err(LoadError::UnsupportedMapper(id)),
        };
        if rom[0x148] != size_code || rom.len() != bytes {
            return Err(LoadError::InvalidCapacity {
                code: rom[0x148],
                bytes: rom.len(),
            });
        }
        if rom[0x149] != if battery { 2 } else { 0 } {
            return Err(LoadError::UnsupportedRam(rom[0x149]));
        }
        let checksum = rom[0x134..=0x14c]
            .iter()
            .fold(0u8, |sum, b| sum.wrapping_sub(*b).wrapping_sub(1));
        if checksum != rom[0x14d] {
            return Err(LoadError::HeaderChecksum);
        }
        if battery {
            let sum = rom[..0x14e]
                .iter()
                .chain(&rom[0x150..])
                .fold(0u16, |sum, &byte| sum.wrapping_add(u16::from(byte)));
            if sum != u16::from_be_bytes([rom[0x14e], rom[0x14f]]) {
                return Err(LoadError::GlobalChecksum);
            }
        }
        Ok(Self {
            rom: rom.into(),
            mbc5,
            ram: battery.then(|| BatteryRam::new(&UNMAPPED_RAM)),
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

    pub fn reset_mapper(&mut self) {
        self.bank = 1;
        if let Some(ram) = &mut self.ram {
            // Reset retains physical bytes but does not complete an interrupted write.
            ram.enabled = false;
            ram.modified = false;
        }
    }

    pub fn save_ram(&self) -> Option<&[u8]> {
        self.ram.as_ref().map(|ram| ram.bytes.as_slice())
    }

    pub fn committed_save(&self) -> Option<(u64, Arc<[u8; SAVE_RAM_BYTES]>)> {
        self.ram
            .as_ref()
            .map(|ram| (ram.generation, ram.committed.clone()))
    }

    pub fn save_ram_enabled(&self) -> Option<bool> {
        self.ram.as_ref().map(|ram| ram.enabled)
    }

    pub fn import_save_ram(&mut self, bytes: &[u8]) -> Result<(), SaveRamError> {
        let ram = self.ram.as_mut().ok_or(SaveRamError::NoCartridgeRam)?;
        *ram = BatteryRam::new(bytes.try_into().map_err(|_| SaveRamError::InvalidLength)?);
        Ok(())
    }

    pub fn mapped_ram_tail(&self, address: u16) -> &[u8] {
        let bytes = self
            .ram
            .as_ref()
            .filter(|ram| ram.enabled)
            .map_or(&UNMAPPED_RAM, |ram| &*ram.bytes);
        &bytes[usize::from(address - 0xa000)..]
    }

    pub fn write(&mut self, address: u16, value: u8) {
        // Only the address lines present on the cartridge are wired.
        if self.mbc5 && (0x2000..=0x2fff).contains(&address) {
            self.bank = value & (self.rom.len() / 0x4000 - 1) as u8;
        } else if let Some(ram) = &mut self.ram {
            match address {
                0..=0x1fff => ram.enable(value),
                0xa000..=0xbfff => ram.write(usize::from(address - 0xa000), value),
                // The only physical RAM bank is zero.
                _ => {}
            }
        }
    }
}
