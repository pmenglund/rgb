//! RGB Pocket's deterministic DMG core. The caller owns pacing and ROM identity.
#![forbid(unsafe_code)]

mod advance;
mod watch;
pub use watch::{Write, Writes};
mod lcd;
pub use advance::{AdvanceError, StopReason};
pub use lcd::{FRAME_CYCLES, HEIGHT, WIDTH};
mod bus;
mod cartridge;
mod cpu;
mod timing;
#[cfg(test)]
mod vectors;

use bus::Bus;
use cartridge::Cartridge;
pub use cartridge::LoadError;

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
        if profile != DMG_ENTRY {
            return Err(LoadError::UnsupportedProfile);
        }
        Ok(Self::start(Cartridge::new(bytes)?))
    }

    fn start(mut cart: Cartridge) -> Self {
        cart.bank = 1;
        let f = if cart.read(0x14d) == 0 { 0x80 } else { 0xb0 };
        Self {
            regs: Registers {
                a: 1,
                f,
                bc: 0x13,
                de: 0xd8,
                hl: 0x14d,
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

    pub fn registers(&self) -> Registers {
        self.regs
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

    /// Active-high bits 0–7 are Right, Left, Up, Down, A, B, Select, Start.
    pub fn set_buttons(&mut self, mask: u8) {
        self.bus.set_buttons(mask);
        if self.bus.peek(0xff00) & 15 != 15 {
            self.stopped = false;
        }
    }
}
