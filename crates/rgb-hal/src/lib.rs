//! Hardware operations used by portable game and VM code.
#![no_std]

/// A Game Boy CPU address within either cartridge ROM window.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RomAddress {
    bank: u8,
    address: u16,
}

impl RomAddress {
    /// Fixed-ROM addresses always address bank zero. The switchable window
    /// uses the specified GBVM bank, including bank zero.
    pub const fn new(bank: u8, address: u16) -> Option<Self> {
        if address >= 0x8000 {
            return None;
        }
        Some(Self { bank, address })
    }

    pub const fn requested_bank(self) -> u8 {
        self.bank
    }

    pub const fn mapped_bank(self) -> u8 {
        if self.address < 0x4000 {
            0
        } else {
            self.bank
        }
    }

    pub const fn address(self) -> u16 {
        self.address
    }
}

pub trait Cartridge {
    /// Returns None when the selected ROM bank or byte is unavailable.
    fn read_rom(&mut self, location: RomAddress) -> Option<u8>;

    /// Read two consecutive bytes as a big-endian u16, or return the first unavailable CPU address.
    /// Each byte uses its own ROM window. Cartridges with observable reads
    /// must read in address order and stop at the first failure.
    fn read_rom_be_u16(&mut self, start: RomAddress) -> Result<u16, u16> {
        let first_byte = self.read_rom(start).ok_or(start.address())?;
        let next = start.address() + 1;
        let second = RomAddress::new(start.requested_bank(), next).ok_or(next)?;
        let second_byte = self.read_rom(second).ok_or(next)?;
        Ok(u16::from_be_bytes([first_byte, second_byte]))
    }
}

/// A CPU address for a byte of video RAM, OAM, or a pilot video register.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VideoAddress(u16);

impl VideoAddress {
    pub const fn new(address: u16) -> Option<Self> {
        match address {
            0x8000..=0x9fff
            | 0xfe00..=0xfe9f
            | 0xff40
            | 0xff42..=0xff43
            | 0xff47..=0xff4b
            | 0xff4f
            | 0xff68..=0xff6b => Some(Self(address)),
            _ => None,
        }
    }

    pub const fn address(self) -> u16 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VideoWrite {
    pub address: VideoAddress,
    pub value: u8,
}

/// Input stays stable throughout a logical frame. At its end the target waits
/// for VBlank and applies the supplied prefix of writes in order while access
/// is legal. The return value is the number applied. The caller owns the
/// remaining suffix. Use end_frame_checked to identify a permanently unsupported
/// address before retrying next frame. On return joypad() supplies
/// the new frame's decoded input. A busy VM pass does not end a frame.
pub trait FrameIo {
    /// False for permanently unavailable registers on this hardware.
    fn supports_video(&self, _address: VideoAddress) -> bool {
        true
    }

    /// Distinguish a permanent address mismatch from a prefix to retry.
    fn end_frame_checked(&mut self, writes: &[VideoWrite]) -> FrameResult {
        let applied = self.end_frame(writes);
        let status = match writes.get(applied) {
            None => FrameStatus::Complete,
            Some(next) if self.supports_video(next.address) => FrameStatus::WindowEnded,
            Some(next) => FrameStatus::Unsupported(next.address),
        };
        FrameResult { applied, status }
    }

    fn joypad(&self) -> u8;
    fn end_frame(&mut self, writes: &[VideoWrite]) -> usize;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameStatus {
    Complete,
    WindowEnded,
    Unsupported(VideoAddress),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameResult {
    pub applied: usize,
    pub status: FrameStatus,
}
