//! Fixed-memory interpreter for the pilot's single-context GBVM programs.
#![no_std]
#![cfg_attr(
    all(feature = "native-sm83", target_arch = "sm83"),
    feature(asm_experimental_arch)
)]

#[cfg(all(feature = "native-sm83", target_arch = "sm83"))]
pub mod native;

use rgb_hal::{Cartridge, RomAddress};

#[cfg(feature = "extended")]
pub mod actors;
#[cfg(feature = "extended")]
pub mod events;
#[cfg(feature = "extended")]
mod instructions;
#[cfg(feature = "extended")]
mod text;
#[cfg(feature = "extended")]
pub mod ui;

pub const GLOBAL_WORDS: usize = 768;
pub const STACK_WORDS: usize = 64;
/// The C scheduler starts its counter at 16 and decrements after each instruction.
pub const INSTRUCTIONS_PER_PASS: usize = 17;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    MissingByte {
        bank: u8,
        address: u16,
    },
    UnsupportedOpcode(u8),
    InvalidVariable(i16),
    StackOverflow,
    StackUnderflow,
    InvalidJoypad(u8),
    #[cfg(feature = "extended")]
    ZeroRandomLimit,
    #[cfg(feature = "extended")]
    MissingFrameClock,
    #[cfg(feature = "extended")]
    UnavailableRegister(rgb_hal::Register),
    #[cfg(feature = "extended")]
    InvalidAccuracy(u8),
    #[cfg(feature = "extended")]
    TextOverflow,
    #[cfg(feature = "extended")]
    MissingTextArgument,
    #[cfg(feature = "extended")]
    InvalidActor(u8),
    #[cfg(feature = "extended")]
    InvalidAnimation(u8),
    #[cfg(feature = "extended")]
    EmptyAnimation,
    Finished,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Word {
    Global(u16),
    Stack(u8),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    Continue,
    Idle,
    Done,
    Exception { code: u8, parameters: u16, len: u8 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Step {
    pub pc: u16,
    pub opcode: u8,
    pub write: Option<(Word, u16)>,
    pub outcome: Outcome,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Pass {
    Busy,
    Idle,
    Done,
    Exception { code: u8, parameters: u16, len: u8 },
}

pub struct Vm {
    bank: u8,
    pc: u16,
    globals: [u16; GLOBAL_WORDS],
    stack: [u16; STACK_WORDS],
    depth: u8,
    finished: bool,
    #[cfg(feature = "extended")]
    lock_count: u8,
    #[cfg(feature = "extended")]
    loaded: bool,
    #[cfg(feature = "extended")]
    rng: u16,
    #[cfg(feature = "extended")]
    actors: [actors::Actor; actors::MAX_ACTORS],
    #[cfg(feature = "extended")]
    events: events::Events,
    #[cfg(feature = "extended")]
    ui: ui::Ui,
    #[cfg(feature = "extended")]
    last_joy: u8,
}

impl Vm {
    pub const fn new(bank: u8, pc: u16) -> Self {
        Self {
            bank,
            pc,
            globals: [0; GLOBAL_WORDS],
            stack: [0; STACK_WORDS],
            depth: 0,
            finished: false,
            #[cfg(feature = "extended")]
            lock_count: 0,
            #[cfg(feature = "extended")]
            loaded: false,
            #[cfg(feature = "extended")]
            rng: 1,
            #[cfg(feature = "extended")]
            actors: [actors::Actor::EMPTY; actors::MAX_ACTORS],
            #[cfg(feature = "extended")]
            events: events::Events::EMPTY,
            #[cfg(feature = "extended")]
            ui: ui::Ui::EMPTY,
            #[cfg(feature = "extended")]
            last_joy: 0,
        }
    }

    /// Reuse statically allocated VM storage for a new script. Target callers
    /// can const-initialize a single Vm and reset it without moving its arrays.
    pub fn reset(&mut self, bank: u8, pc: u16) {
        self.bank = bank;
        self.pc = pc;
        self.globals.fill(0);
        self.stack.fill(0);
        self.depth = 0;
        self.finished = false;
        #[cfg(feature = "extended")]
        {
            self.lock_count = 0;
            self.loaded = false;
            self.rng = 1;
            self.actors.fill(actors::Actor::EMPTY);
            self.events = events::Events::EMPTY;
            self.ui = ui::Ui::EMPTY;
            self.last_joy = 0;
        }
    }

    #[cfg(feature = "extended")]
    pub fn lock_count(&self) -> u8 {
        self.lock_count
    }

    /// Signal the successful restoration of a saved game to VM_POLL_LOADED.
    #[cfg(feature = "extended")]
    pub fn mark_loaded(&mut self) {
        self.loaded = true;
    }

    pub fn pc(&self) -> u16 {
        self.pc
    }
    pub fn bank(&self) -> u8 {
        self.bank
    }
    pub fn globals(&self) -> &[u16; GLOBAL_WORDS] {
        &self.globals
    }
    pub fn globals_mut(&mut self) -> &mut [u16; GLOBAL_WORDS] {
        &mut self.globals
    }
    pub fn stack(&self) -> &[u16] {
        &self.stack[..usize::from(self.depth)]
    }

    fn variable(&self, index: i16) -> Result<Word, Error> {
        if index < 0 {
            let position = i16::from(self.depth) + index;
            return u8::try_from(position)
                .map(Word::Stack)
                .map_err(|_| Error::InvalidVariable(index));
        }
        #[cfg(feature = "extended")]
        if let Some(offset) = (index as usize).checked_sub(instructions::STACK_BASE) {
            if offset < STACK_WORDS {
                return Ok(Word::Stack(offset as u8));
            }
        }
        if (index as usize) < GLOBAL_WORDS {
            Ok(Word::Global(index as u16))
        } else {
            Err(Error::InvalidVariable(index))
        }
    }

    fn read_word(&self, word: Word) -> u16 {
        match word {
            Word::Global(index) => self.globals[usize::from(index)],
            Word::Stack(index) => self.stack[usize::from(index)],
        }
    }

    /// Run one scheduler pass for this context. A busy result retains the
    /// current logical frame. The callback sees the committed state after
    /// every instruction, including STOP and instructions that yield.
    pub fn run_pass(
        &mut self,
        cart: &mut impl Cartridge,
        joy0: u8,
        mut observe: impl FnMut(Step, &Self),
    ) -> Result<Pass, Error> {
        let pass = self.schedule(|vm| vm.step(cart, joy0), &mut observe)?;
        #[cfg(feature = "extended")]
        if pass == Pass::Idle {
            self.last_joy = joy0;
        }
        Ok(pass)
    }

    fn schedule(
        &mut self,
        mut execute: impl FnMut(&mut Self) -> Result<Step, Error>,
        observe: &mut impl FnMut(Step, &Self),
    ) -> Result<Pass, Error> {
        if self.finished {
            return Ok(Pass::Done);
        }
        for _ in 0..INSTRUCTIONS_PER_PASS {
            let step = execute(self)?;
            observe(step, self);
            match step.outcome {
                Outcome::Continue => {}
                Outcome::Done => return Ok(Pass::Done),
                Outcome::Idle => return Ok(Pass::Idle),
                Outcome::Exception {
                    code,
                    parameters,
                    len,
                } => {
                    return Ok(Pass::Exception {
                        code,
                        parameters,
                        len,
                    });
                }
            }
        }
        #[cfg(feature = "extended")]
        if self.lock_count != 0 {
            return Ok(Pass::Idle);
        }
        Ok(Pass::Busy)
    }

    /// Decode and execute one instruction. A failed instruction leaves VM
    /// state intact. Cartridge reads remain visible through the HAL.
    pub fn step(&mut self, cart: &mut impl Cartridge, joy0: u8) -> Result<Step, Error> {
        if self.finished {
            return Err(Error::Finished);
        }
        let start = self.pc;
        let mut stream = Stream {
            cart,
            bank: self.bank,
            address: start,
        };
        let opcode = stream.byte()?;
        let mut outcome = Outcome::Continue;
        let mut write = None;
        match opcode {
            0x00 => {
                self.finished = true;
                #[cfg(feature = "extended")]
                {
                    self.lock_count = 0;
                }
                stream.address = start;
                outcome = Outcome::Done;
            }
            0x01 => {
                let value = stream.word()?;
                if usize::from(self.depth) == STACK_WORDS {
                    return Err(Error::StackOverflow);
                }
                write = Some((Word::Stack(self.depth), value));
                self.depth += 1;
            }
            0x02 => {
                self.depth = self
                    .depth
                    .checked_sub(stream.byte()?)
                    .ok_or(Error::StackUnderflow)?;
            }
            0x09 => stream.address = stream.word()?,
            0x13 => {
                let source = self.variable(stream.word()? as i16)?;
                let target = self.variable(stream.word()? as i16)?;
                write = Some((target, self.read_word(source)));
            }
            0x14 => {
                let value = stream.word()?;
                let target = self.variable(stream.word()? as i16)?;
                write = Some((target, value));
            }
            0x18 => outcome = Outcome::Idle,
            0x27 => {
                let len = stream.byte()?;
                let code = stream.byte()?;
                let parameters = stream.address;
                stream.address = stream.address.wrapping_add(u16::from(len));
                if code != 0 {
                    outcome = Outcome::Exception {
                        code,
                        parameters,
                        len,
                    };
                }
            }
            #[cfg(feature = "extended")]
            0x52 => {
                let mask = stream.byte()?;
                if joy0 == self.last_joy || joy0 & mask == 0 {
                    stream.address = start;
                    outcome = Outcome::Idle;
                }
            }
            0x54 => {
                let pad = stream.byte()?;
                let target = self.variable(stream.word()? as i16)?;
                let value = match pad {
                    0 => joy0,
                    1..=3 => 0, // Single-controller DMG fixture.
                    _ => return Err(Error::InvalidJoypad(pad)),
                };
                write = Some((target, u16::from(value)));
            }
            #[cfg(feature = "extended")]
            _ => write = self.extended_step(opcode, &mut stream)?,
            #[cfg(not(feature = "extended"))]
            _ => return Err(Error::UnsupportedOpcode(opcode)),
        }
        if let Some((word, value)) = write {
            match word {
                Word::Global(index) => commit_word(&mut self.globals[usize::from(index)], value),
                Word::Stack(index) => commit_word(&mut self.stack[usize::from(index)], value),
            }
        }
        self.pc = stream.address;
        Ok(Step {
            pc: start,
            opcode,
            write,
            outcome,
        })
    }
}

// Keep the two linked byte stores observable, including repeated equal values.
#[inline(never)]
#[export_name = "rgb_vm_commit_word"]
fn commit_word(slot: &mut u16, value: u16) {
    *slot = value;
}

struct Stream<'a, C> {
    cart: &'a mut C,
    bank: u8,
    address: u16,
}

impl<C: Cartridge> Stream<'_, C> {
    fn byte(&mut self) -> Result<u8, Error> {
        let error = Error::MissingByte {
            bank: self.bank,
            address: self.address,
        };
        let location = RomAddress::new(self.bank, self.address).ok_or(error)?;
        let value = self.cart.read_rom(location).ok_or(error)?;
        self.address = self.address.wrapping_add(1);
        Ok(value)
    }

    fn word(&mut self) -> Result<u16, Error> {
        Ok(u16::from_be_bytes([self.byte()?, self.byte()?]))
    }
}
