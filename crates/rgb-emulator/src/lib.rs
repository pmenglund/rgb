//! RGB Pocket's deterministic DMG and CGB core. The caller owns pacing and ROM identity.
#![forbid(unsafe_code)]

mod advance;
mod apu;
pub use apu::{AudioPreview, AUDIO_HZ, AUDIO_QUEUE_FRAMES};
mod watch;
pub use watch::{Write, Writes};
mod lcd;
pub use advance::{AdvanceError, StopReason};
pub use lcd::{FRAME_CYCLES, HEIGHT, WIDTH};
mod bus;
mod cartridge;
mod color;
mod cpu;
mod timing;
#[cfg(test)]
mod vectors;

use bus::Bus;
use cartridge::Cartridge;
pub use cartridge::{LoadError, SaveRamError, MAX_ROM_BYTES, SAVE_RAM_BYTES};
use std::sync::Arc;

pub const CGB_ENTRY: &str = "cgb-entry-v1";
pub const DMG_ENTRY: &str = "dmg-entry-v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Registers {
    pub a: u8,
    pub f: u8,
    pub bc: u16,
    pub de: u16,
    pub hl: u16,
    pub sp: u16,
    pub pc: u16,
    pub ime: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fault {
    pub pc: u16,
    pub opcode: u8,
    /// None until the LCD has completed a picture.
    pub last_frame: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Instruction,
    Interrupt {
        vector: u16,
    },
    Halted,
    Stalled,
    /// Clock suspended. Wait for a selected button before stepping again.
    Stopped,
}

pub struct Machine {
    regs: Registers,
    bus: Bus,
    enable_pending: bool,
    halted: bool,
    halt_bug: bool,
    stopped: bool,
    fault: Option<Fault>,
    in_flight: Option<advance::InFlight>,
}

impl Machine {
    pub fn load(bytes: Vec<u8>, profile: &str) -> Result<Self, LoadError> {
        if !matches!(profile, DMG_ENTRY | CGB_ENTRY) {
            return Err(LoadError::UnsupportedProfile);
        }
        Ok(Self::start(Cartridge::new(bytes, profile == CGB_ENTRY)?))
    }

    fn start(mut cart: Cartridge) -> Self {
        cart.reset_mapper();
        let f = if cart.read(0x14d) == 0 { 0x80 } else { 0xb0 };
        let cgb = cart.cgb;
        Self {
            regs: Registers {
                a: if cgb { 0x11 } else { 1 },
                f: if cgb { 0x80 } else { f },
                bc: if cgb { 0 } else { 0x13 },
                de: if cgb { 0xff56 } else { 0xd8 },
                hl: if cgb { 0x0d } else { 0x14d },
                sp: 0xfffe,
                pc: 0x100,
                ime: false,
            },
            bus: Bus::new(cart),
            enable_pending: false,
            halted: false,
            halt_bug: false,
            stopped: false,
            fault: None,
            in_flight: None,
        }
    }

    /// Verify and construct the entire replacement before discarding any state.
    pub fn replace(&mut self, bytes: Vec<u8>, profile: &str) -> Result<(), LoadError> {
        *self = Self::load(bytes, profile)?;
        Ok(())
    }

    pub fn reset(&mut self) {
        *self = Self::start(self.bus.cart.clone());
    }

    /// The physical cartridge RAM, including any writes in progress.
    pub fn save_ram(&self) -> Option<&[u8]> {
        self.bus.cart.save_ram()
    }

    /// Import a complete physical image before beginning an emulation run.
    pub fn import_save_ram(&mut self, bytes: &[u8]) -> Result<(), SaveRamError> {
        if self.cycles() != 0 {
            return Err(SaveRamError::AlreadyStarted);
        }
        self.bus.cart.import_save_ram(bytes)
    }

    pub fn save_ram_enabled(&self) -> Option<bool> {
        self.bus.cart.save_ram_enabled()
    }

    /// The last transaction completed by disabling RAM and its dirty generation.
    /// Generation zero represents the initial image.
    pub fn committed_save(&self) -> Option<(u64, Arc<[u8; SAVE_RAM_BYTES]>)> {
        self.bus.cart.committed_save()
    }

    /// Drain interleaved signed 16-bit stereo at AUDIO_HZ. Returns the number
    /// of samples written, in complete L/R pairs. The newest 4096 frames are
    /// retained if the host falls behind. Reading never advances emulation.
    pub fn drain_audio(&mut self, samples: &mut [i16]) -> usize {
        self.bus.apu.drain(samples)
    }

    /// Drop queued output on host transitions without changing the sound chip.
    pub fn discard_audio(&mut self) {
        self.bus.apu.discard();
    }

    pub fn is_cgb(&self) -> bool {
        self.bus.cart.cgb
    }

    pub fn registers(&self) -> Registers {
        self.regs
    }
    /// One CPU machine cycle in units of the base 4,194,304 Hz clock.
    pub fn cycle_width(&self) -> u64 {
        self.bus.dots_per_cycle()
    }
    pub fn cycles(&self) -> u64 {
        self.bus.cycles
    }
    pub fn bank(&self) -> u8 {
        self.bus.cart.bank
    }
    pub fn buttons(&self) -> u8 {
        self.bus.buttons
    }
    pub fn peek(&self, address: u16) -> u8 {
        self.bus.peek(address)
    }

    /// Borrow bytes with the same values as repeated `peek` calls. A range
    /// crossing a bank boundary or containing I/O may require individual reads.
    pub fn peek_slice(&self, address: u16, len: usize) -> Option<&[u8]> {
        self.bus.peek_slice(address, len)
    }

    /// Active-high bits 0–7 are Right, Left, Up, Down, A, B, Select, Start.
    pub fn set_buttons(&mut self, mask: u8) {
        self.bus.set_buttons(mask);
        if self.bus.peek(0xff00) & 15 != 15 {
            self.stopped = false;
        }
    }
}
