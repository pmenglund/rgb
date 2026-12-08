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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u16)]
pub enum Register {
    LcdControl = 0xff40,
    MasterVolume = 0xff24,
}

pub trait Cartridge {
    /// Select the cartridge RAM bank, including mapper-specific flags.
    fn select_ram(&mut self, _bank: u8) -> bool {
        false
    }
    fn latch_rtc(&mut self) -> bool {
        false
    }
    fn read_ram_port(&self) -> Option<u8> {
        None
    }
    fn write_ram_port(&mut self, _value: u8) -> bool {
        false
    }

    fn read_register(&self, _register: Register) -> Option<u8> {
        None
    }
    fn write_register(&mut self, _register: Register, _value: u8) -> bool {
        false
    }

    /// Returns None when the selected ROM bank or byte is unavailable.
    fn read_rom(&mut self, location: RomAddress) -> Option<u8>;

    /// Snapshot of the game platform's wrapping 16-bit VBlank clock.
    fn frame_counter(&self) -> Option<u16> {
        None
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
