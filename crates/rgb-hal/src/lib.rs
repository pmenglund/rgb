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

/// An immutable, contiguous mapping within bank zero's fixed 16 KiB window.
#[derive(Clone, Copy)]
pub struct FixedRom<'a> {
    origin: u16,
    bytes: &'a [u8],
}

impl<'a> FixedRom<'a> {
    pub fn new(origin: u16, bytes: &'a [u8]) -> Option<Self> {
        let end = usize::from(origin).checked_add(bytes.len())?;
        (origin < 0x4000 && end <= 0x4000).then_some(Self { origin, bytes })
    }

    /// The complete fixed mapping, starting at `origin()`.
    pub fn bytes(&self) -> &'a [u8] {
        self.bytes
    }

    pub fn origin(&self) -> u16 {
        self.origin
    }

    /// The readable suffix, or an empty slice for any unmapped address.
    pub fn tail(&self, address: u16) -> &'a [u8] {
        // Earlier addresses wrap above the maximum slice length. Switched
        // and non-ROM addresses are already beyond the validated end.
        let offset = address.wrapping_sub(self.origin);
        if usize::from(offset) >= self.bytes.len() {
            return &[];
        }
        &self.bytes[usize::from(offset)..]
    }
}

pub type FixedRomReader<C> = fn(&C) -> FixedRom<'_>;

pub trait Cartridge {
    /// Opt in only when all readable ROM is one immutable slice in 0000–3FFF
    /// and reads have no side effects. The slice must match read_rom for every
    /// requested bank. A type-level choice lets small cartridges link only one
    /// decoder. Mappers and cartridges that observe reads use the default.
    fn fixed_rom() -> Option<FixedRomReader<Self>>
    where
        Self: Sized,
    {
        None
    }

    /// Transmit a 128-bit Super Game Boy command packet on P14/P15.
    fn sgb_packet(&mut self, _packet: &[u8; 16]) -> bool {
        false
    }
    /// Arm a serial transfer. External clocks arrive from the link partner.
    fn serial_start(&mut self, _byte: u8, _internal: bool) -> bool {
        false
    }
    /// Clock one byte through the hardware serial port and sample its reply.
    fn serial_exchange(&mut self, _byte: u8) -> Option<u8> {
        None
    }
    /// Change the serial IRQ enable bit, returning its previous state.
    fn serial_interrupt(&mut self, _enabled: bool) -> Option<bool> {
        None
    }
    /// Dispatch a cartridge-provided tracker routine through its linked ABI.
    fn music_routine(
        &mut self,
        _bank: u8,
        _address: u16,
        _tick: u8,
        _channel: u8,
        _param: u8,
    ) -> bool {
        false
    }
    fn modal_input(&mut self) -> Option<u8> {
        None
    }
    fn wait_vblank(&mut self) -> bool {
        false
    }
    fn color_hardware(&self) -> bool {
        false
    }
    fn read_vram(&mut self, bank: u8, address: u16) -> Option<u8> {
        if bank == 0 && (0x8000..0xa000).contains(&address) {
            self.read_memory(address)
        } else {
            None
        }
    }
    fn write_vram(&mut self, bank: u8, address: u16, value: u8) -> bool {
        bank == 0 && (0x8000..0xa000).contains(&address) && self.write_memory(address, value)
    }
    #[cfg(target_arch = "sm83")]
    fn code_banks(&self) -> Option<CodeBanks> {
        None
    }
    fn debug_break(&mut self, _wait_for_vblank: bool) -> bool {
        false
    }
    /// Byte access to the script-visible, linked CPU address space outside ROM.
    fn read_memory(&mut self, _address: u16) -> Option<u8> {
        None
    }
    fn write_memory(&mut self, _address: u16, _value: u8) -> bool {
        false
    }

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

    /// Optionally fetch N bytes starting at the CPU address in bank zero.
    /// Every byte must match read_rom for any requested bank and the whole
    /// block must lie in the immutable 0000–3FFF window.
    /// Return None without reading if the range is unavailable or reads
    /// have side effects. Callers then use the ordered single-operand path.
    fn fixed_operands<const N: usize>(&self, _address: u16) -> Option<[u8; N]>
    where
        Self: Sized,
    {
        None
    }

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

/// The mapper shadow used by linked banked code. Only the target adapter
/// constructs this capability, after claiming exclusive mapper ownership.
#[cfg(target_arch = "sm83")]
#[derive(Clone, Copy)]
pub struct CodeBanks(*mut u8);

#[cfg(target_arch = "sm83")]
impl CodeBanks {
    /// # Safety
    /// The shadow must remain valid and mirror the selected ROM bank. Exclude
    /// interrupts that can change the mapper or execute from the switched window.
    pub unsafe fn claim(shadow: *mut u8) -> Self {
        Self(shadow)
    }

    /// # Safety
    /// The callback and all of its callees and data must be linked into the
    /// selected bank or fixed ROM. No references into this bank may escape.
    #[inline(never)]
    #[link_section = ".text.rrt0"]
    pub unsafe fn run<T>(&self, bank: u8, call: impl FnOnce() -> T) -> T {
        let prior = core::ptr::read_volatile(self.0);
        if prior == bank {
            return call();
        }
        core::ptr::write_volatile(self.0, bank);
        core::ptr::write_volatile(0x2000 as *mut u8, bank);
        let result = call();
        core::ptr::write_volatile(self.0, prior);
        core::ptr::write_volatile(0x2000 as *mut u8, prior);
        result
    }
}

/// Optional pulse channel and two fixed battery records. A write commits
/// byte zero last. Unavailable RAM reads as erased and rejects writes.
pub trait GameIo {
    fn pulse(&mut self, period: u16, envelope: u8);
    fn read_slot(&mut self, second: bool) -> [u8; 10];
    fn write_slot(&mut self, second: bool, data: &[u8; 10]) -> bool;
}
