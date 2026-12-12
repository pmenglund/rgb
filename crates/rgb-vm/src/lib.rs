//! Fixed-memory interpreter for the pilot's single-context GBVM programs.
#![no_std]
#![cfg_attr(
    all(feature = "native-sm83", target_arch = "sm83"),
    feature(asm_experimental_arch)
)]

#[cfg(all(feature = "native-sm83", target_arch = "sm83"))]
pub mod native;

use rgb_hal::{Cartridge, RomAddress};

#[cfg(not(feature = "extended"))]
mod fixed;

#[cfg(feature = "extended")]
pub mod actors;
#[cfg(feature = "extended")]
pub mod audio;
#[cfg(feature = "extended")]
pub mod camera;
#[cfg(feature = "extended")]
pub mod dialog;
#[cfg(feature = "extended")]
pub mod events;
#[cfg(feature = "extended")]
pub mod graphics;
#[cfg(feature = "extended")]
mod instructions;
#[cfg(feature = "extended")]
pub mod link;
#[cfg(feature = "extended")]
mod mapper;
#[cfg(feature = "extended")]
pub mod motion;
#[cfg(feature = "extended")]
pub mod palette;
#[cfg(feature = "extended")]
mod printer;
#[cfg(feature = "extended")]
pub mod projectiles;
#[cfg(feature = "extended")]
mod rpn;
#[cfg(feature = "extended")]
pub mod save;
#[cfg(feature = "extended")]
pub mod scene;
#[cfg(feature = "extended")]
mod text;
#[cfg(feature = "extended")]
mod threads;
#[cfg(feature = "extended")]
pub mod tracker;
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
    UnavailableMapper,
    #[cfg(feature = "extended")]
    MissingSaveLayout,
    #[cfg(feature = "extended")]
    SceneStackFull,
    #[cfg(feature = "extended")]
    SceneStackEmpty,
    #[cfg(feature = "extended")]
    UnmappedAddress(u16),
    #[cfg(feature = "extended")]
    UnavailableBreakpoint,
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
    InvalidProjectile(u8),
    #[cfg(feature = "extended")]
    InvalidGlyphWidth(u8),
    #[cfg(feature = "extended")]
    InvalidMenuIndex(u8),
    #[cfg(feature = "extended")]
    InvalidNote(u8),
    #[cfg(feature = "extended")]
    UnboundMusicRoutine(u16),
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

#[cfg_attr(feature = "extended", repr(C))]
pub struct Vm {
    bank: u8,
    // Keep depth near the compact VM header for stack-relative accesses.
    // The extended VM retains its existing repr(C) field order below.
    #[cfg(not(feature = "extended"))]
    depth: u8,
    pc: u16,
    globals: [u16; GLOBAL_WORDS],
    #[cfg(feature = "extended")]
    other_stacks: [[u16; STACK_WORDS]; threads::CONTEXTS - 1],
    stack: [u16; STACK_WORDS],
    #[cfg(feature = "extended")]
    threads: threads::Threads,
    #[cfg(feature = "extended")]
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
    #[cfg(feature = "extended")]
    ram_bank: u8,
    #[cfg(feature = "extended")]
    save: save::SaveLayout,
    #[cfg(feature = "extended")]
    scenes: scene::Scenes,
    #[cfg(feature = "extended")]
    world: motion::World,
    #[cfg(feature = "extended")]
    graphics: graphics::Graphics,
    #[cfg(feature = "extended")]
    palettes: palette::Palettes,
    #[cfg(feature = "extended")]
    link: link::Link,
    #[cfg(feature = "extended")]
    projectiles: projectiles::Projectiles,
    #[cfg(feature = "extended")]
    camera: camera::Camera,
    #[cfg(feature = "extended")]
    dialog: dialog::Dialog,
    #[cfg(feature = "extended")]
    audio: audio::Audio,
    #[cfg(feature = "extended")]
    exception_bank: u8,
}

impl Vm {
    pub const fn new(bank: u8, pc: u16) -> Self {
        Self {
            bank,
            pc,
            globals: [0; GLOBAL_WORDS],
            stack: [0; STACK_WORDS],
            #[cfg(feature = "extended")]
            other_stacks: [[0; STACK_WORDS]; threads::CONTEXTS - 1],
            #[cfg(feature = "extended")]
            threads: threads::Threads::new(pc, bank),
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
            #[cfg(feature = "extended")]
            ram_bank: 0,
            #[cfg(feature = "extended")]
            save: save::SaveLayout::UNCONFIGURED,
            #[cfg(feature = "extended")]
            scenes: scene::Scenes::EMPTY,
            #[cfg(feature = "extended")]
            world: motion::World::EMPTY,
            #[cfg(feature = "extended")]
            graphics: graphics::Graphics::EMPTY,
            #[cfg(feature = "extended")]
            palettes: palette::Palettes::EMPTY,
            #[cfg(feature = "extended")]
            link: link::Link::EMPTY,
            #[cfg(feature = "extended")]
            projectiles: projectiles::Projectiles::EMPTY,
            #[cfg(feature = "extended")]
            camera: camera::Camera::EMPTY,
            #[cfg(feature = "extended")]
            dialog: dialog::Dialog::EMPTY,
            #[cfg(feature = "extended")]
            audio: audio::Audio::EMPTY,
            #[cfg(feature = "extended")]
            exception_bank: 0,
        }
    }

    /// Initialize a fresh target WRAM allocation in place, without embedding
    /// an image of the VM's entire zero-filled heap and stacks in the ROM.
    #[cfg(feature = "extended")]
    pub fn init_in(storage: &mut core::mem::MaybeUninit<Self>, bank: u8, pc: u16) -> &mut Self {
        let vm = storage.as_mut_ptr();
        unsafe {
            // All fields outside Threads are integers, booleans or aggregates
            // of those, for which all-zero is a valid value. Initialize thread
            // metadata (including its Options) before borrowing the live Vm.
            vm.write_bytes(0, 1);
            core::ptr::addr_of_mut!((*vm).threads).write(threads::Threads::new(pc, bank));
            (*vm).projectiles.reset_pool();
            (*vm).audio.bank = 255;
            (*vm).audio.sfx_bank = 255;
            (*vm).link.exchange = 15;
            (*vm).bank = bank;
            (*vm).pc = pc;
            (*vm).rng = 1;
            storage.assume_init_mut()
        }
    }

    /// Clear all game globals and stack storage, then start at the given entry.
    pub fn reset(&mut self, bank: u8, pc: u16) {
        self.globals.fill(0);
        self.stack.fill(0);
        #[cfg(feature = "extended")]
        {
            self.other_stacks.fill([0; STACK_WORDS]);
            self.loaded = false;
            self.rng = 1;
            self.actors.fill(actors::Actor::EMPTY);
            self.events = events::Events::EMPTY;
            self.ui = ui::Ui::EMPTY;
            self.last_joy = 0;
            self.ram_bank = 0;
            self.scenes = scene::Scenes::EMPTY;
            self.world = motion::World::EMPTY;
            self.graphics = graphics::Graphics::EMPTY;
            self.palettes = palette::Palettes::EMPTY;
            self.link = link::Link::EMPTY;
            self.projectiles = projectiles::Projectiles::EMPTY;
            self.camera = camera::Camera::EMPTY;
            self.dialog = dialog::Dialog::EMPTY;
            self.audio = audio::Audio::EMPTY;
        }
        self.start_context(bank, pc);
    }

    /// Replace the running scripts with one fresh context, keeping game state.
    /// Mark the old scripts' handles complete so that joins can still finish.
    pub fn start_script(&mut self, bank: u8, pc: u16) {
        #[cfg(feature = "extended")]
        self.finish_script_handles();
        self.start_context(bank, pc);
    }

    fn start_context(&mut self, bank: u8, pc: u16) {
        self.bank = bank;
        self.pc = pc;
        self.depth = 0;
        self.finished = false;
        #[cfg(feature = "extended")]
        {
            self.lock_count = 0;
            self.threads = threads::Threads::new(pc, bank);
            self.exception_bank = 0;
        }
    }

    #[cfg(feature = "extended")]
    pub fn lock_count(&self) -> u8 {
        self.threads.locks
    }

    /// Signal the successful restoration of a saved game to VM_POLL_LOADED.
    #[cfg(feature = "extended")]
    pub fn mark_loaded(&mut self) {
        self.loaded = true;
    }

    #[cfg(feature = "extended")]
    pub fn exception_bank(&self) -> u8 {
        self.exception_bank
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
    #[cfg(feature = "extended")]
    fn stack_for_mut(&mut self, id: u8) -> &mut [u16; STACK_WORDS] {
        if id == 1 {
            &mut self.stack
        } else {
            &mut self.other_stacks[threads::CONTEXTS - usize::from(id)]
        }
    }

    fn active_stack(&self) -> &[u16; STACK_WORDS] {
        #[cfg(feature = "extended")]
        if self.threads.current != 1 {
            return &self.other_stacks[threads::CONTEXTS - usize::from(self.threads.current)];
        }
        &self.stack
    }

    fn active_stack_mut(&mut self) -> &mut [u16; STACK_WORDS] {
        #[cfg(feature = "extended")]
        if self.threads.current != 1 {
            return &mut self.other_stacks[threads::CONTEXTS - usize::from(self.threads.current)];
        }
        &mut self.stack
    }

    pub fn stack(&self) -> &[u16] {
        &self.active_stack()[..usize::from(self.depth)]
    }

    fn variable(&self, index: i16) -> Result<Word, Error> {
        if (index as u16) < GLOBAL_WORDS as u16 {
            return Ok(Word::Global(index as u16));
        }
        if index < 0 {
            let position = i16::from(self.depth) + index;
            return u8::try_from(position)
                .map(Word::Stack)
                .map_err(|_| Error::InvalidVariable(index));
        }
        #[cfg(feature = "extended")]
        if (index as usize) < GLOBAL_WORDS + threads::CONTEXTS * STACK_WORDS {
            if let Some(offset) = (index as usize).checked_sub(self.stack_base()) {
                if offset < STACK_WORDS {
                    return Ok(Word::Stack(offset as u8));
                }
            }
            return Ok(Word::Global(index as u16));
        }
        Err(Error::InvalidVariable(index))
    }

    fn read_word(&self, word: Word) -> u16 {
        match word {
            #[cfg(feature = "extended")]
            Word::Global(index) if usize::from(index) >= GLOBAL_WORDS => {
                let n = usize::from(index) - GLOBAL_WORDS;
                if n / STACK_WORDS == threads::CONTEXTS - 1 {
                    self.stack[n % STACK_WORDS]
                } else {
                    self.other_stacks[n / STACK_WORDS][n % STACK_WORDS]
                }
            }
            Word::Global(index) => self.globals[usize::from(index)],
            Word::Stack(index) => self.active_stack()[usize::from(index)],
        }
    }

    /// Run one scheduler pass for this context. A busy result retains the
    /// current logical frame. The callback sees the committed state after
    /// every instruction, including STOP and instructions that yield.
    pub fn run_pass<C: Cartridge>(
        &mut self,
        cart: &mut C,
        joy0: u8,
        mut observe: impl FnMut(Step, &Self),
    ) -> Result<Pass, Error> {
        #[cfg(not(feature = "extended"))]
        {
            // A completed compact context does not need a cartridge mapping.
            // The extended scheduler may still have other runnable contexts.
            if self.finished {
                return Ok(Pass::Done);
            }
            if let Some(read) = C::fixed_rom() {
                return self.fixed_pass(read(cart), joy0, observe);
            }
        }
        #[cfg(not(feature = "extended"))]
        let result = self.schedule(|vm| vm.step(cart, joy0), &mut observe);
        #[cfg(feature = "extended")]
        let result = self.schedule(|vm| {
            let step = vm.step(cart, joy0)?;
            observe(step, vm);
            Ok(step.outcome)
        });
        #[cfg(feature = "extended")]
        if result == Ok(Pass::Idle) {
            self.end_input_frame(joy0);
        }
        result
    }

    /// Capture the selected context at dispatch, including scheduler writes since
    /// the previous instruction. Pair each snapshot with its committed step.
    #[cfg(feature = "extended")]
    pub fn trace_pass<T>(
        &mut self,
        cart: &mut impl Cartridge,
        joy: u8,
        mut before: impl FnMut(&Self) -> T,
        mut after: impl FnMut(T, Step, &Self),
    ) -> Result<Pass, Error> {
        let pass = self.schedule(|vm| {
            let entry = before(vm);
            let step = vm.step(cart, joy)?;
            after(entry, step, vm);
            Ok(step.outcome)
        })?;
        if pass == Pass::Idle {
            self.end_input_frame(joy);
        }
        Ok(pass)
    }

    #[cfg(not(feature = "extended"))]
    fn schedule(
        &mut self,
        mut execute: impl FnMut(&mut Self) -> Result<Step, Error>,
        observe: &mut impl FnMut(Step, &Self),
    ) -> Result<Pass, Error> {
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
    /// state intact for fixed single-store instructions. RPN evaluates its
    /// inline program in order, including writes before a malformed operand.
    /// Cartridge reads remain visible through the HAL.
    pub fn step(&mut self, cart: &mut impl Cartridge, joy0: u8) -> Result<Step, Error> {
        #[cfg(all(feature = "native-sm83", target_arch = "sm83"))]
        {
            let banks = cart.code_banks().ok_or(Error::UnavailableMapper)?;
            unsafe { banks.run(1, || self.dispatch(cart, joy0, |step, _| step)) }
        }
        #[cfg(not(all(feature = "native-sm83", target_arch = "sm83")))]
        self.dispatch(cart, joy0, |step, _| step)
    }

    #[cfg_attr(all(feature = "native-sm83", target_arch = "sm83"), inline(never))]
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.dispatch"
    )]
    // Let a pass consume the committed step here. Untraced SM83 builds
    // then return only the outcome, while step() still returns all fields.
    fn dispatch<T>(
        &mut self,
        cart: &mut impl Cartridge,
        joy0: u8,
        observe: impl FnOnce(Step, &Self) -> T,
    ) -> Result<T, Error> {
        if self.finished {
            return Err(Error::Finished);
        }
        let start = self.pc;
        // Read the opcode at the current PC before constructing the operand
        // stream. On SM83 this avoids a separate mutable stream call on every
        // instruction. A valid ROM address is below 8000, so +1 fits.
        let opcode = RomAddress::new(self.bank, start)
            .and_then(|location| cart.read_rom(location))
            .ok_or(Error::MissingByte {
                bank: self.bank,
                address: start,
            })?;
        if opcode == 0 {
            self.finished = true;
            return Ok(observe(
                Step {
                    pc: start,
                    opcode,
                    write: None,
                    outcome: Outcome::Done,
                },
                self,
            ));
        }
        #[cfg(feature = "extended")]
        let joy0 = self.effective_joy(joy0);
        let mut stream = Stream {
            cart,
            bank: self.bank,
            address: start + 1,
        };
        let mut outcome = Outcome::Continue;
        let mut write = None;
        match opcode {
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
            // Keep calls, returns and transfers in the first dispatch.
            // A second interpreter frame is costly on the SM83.
            #[cfg(feature = "extended")]
            0x04 | 0x0a => {
                let destination = stream.word()?;
                let far = opcode == 0x0a;
                let bank = if far { stream.byte()? } else { self.bank };
                let depth = self.room_for(if far { 2 } else { 1 })?;
                let slot = self.depth;
                if far {
                    commit_word(
                        &mut self.active_stack_mut()[usize::from(slot)],
                        stream.address,
                    );
                    write = Some((Word::Stack(slot + 1), u16::from(self.bank)));
                } else {
                    write = Some((Word::Stack(slot), stream.address));
                }
                self.depth = depth;
                self.bank = bank;
                stream.address = destination;
            }
            #[cfg(feature = "extended")]
            0x05 | 0x0b => {
                let args = stream.byte()?;
                let far = opcode == 0x0b;
                let ret = self.pop_count(if far { 2 } else { 1 })?;
                self.depth = ret.checked_sub(args).ok_or(Error::StackUnderflow)?;
                stream.address = self.active_stack()[usize::from(ret)];
                if far {
                    self.bank = self.active_stack()[usize::from(ret) + 1] as u8;
                }
            }
            #[cfg(feature = "extended")]
            0x06 => {
                let (address, bank, size, dst) = if let Some([ah, al, bank, size, dh, dl]) =
                    stream.cart.fixed_operands(stream.address)
                {
                    stream.address += 6;
                    (
                        u16::from_be_bytes([ah, al]),
                        bank,
                        size,
                        i16::from_be_bytes([dh, dl]),
                    )
                } else {
                    (
                        stream.word()?,
                        stream.byte()?,
                        stream.byte()?,
                        stream.word()? as i16,
                    )
                };
                let dest = self.variable(dst)?;
                let missing = |address| Error::MissingByte { bank, address };
                let at = RomAddress::new(bank, address).ok_or_else(|| missing(address))?;
                let value = if size == 0 {
                    u16::from(stream.cart.read_rom(at).ok_or_else(|| missing(address))?)
                } else {
                    stream
                        .cart
                        .read_rom_be_u16(at)
                        .map_err(missing)?
                        .swap_bytes()
                };
                write = Some((dest, value));
            }
            0x09 => stream.address = stream.word()?,
            #[cfg(not(feature = "extended"))]
            0x13 => {
                let source = self.variable(stream.word()? as i16)?;
                let target = self.variable(stream.word()? as i16)?;
                write = Some((target, self.read_word(source)));
            }
            0x14 => {
                let (value, index) =
                    if let Some([hi, lo, dh, dl]) = stream.cart.fixed_operands(stream.address) {
                        stream.address += 4;
                        (u16::from_be_bytes([hi, lo]), i16::from_be_bytes([dh, dl]))
                    } else {
                        (stream.word()?, stream.word()? as i16)
                    };
                write = Some((self.variable(index)?, value));
            }
            #[cfg(feature = "extended")]
            0x13 | 0x28 | 0x29 => {
                let (mut src, mut dest) =
                    if let Some([sh, sl, dh, dl]) = stream.cart.fixed_operands(stream.address) {
                        stream.address += 4;
                        let src = u16::from_be_bytes([sh, sl]);
                        let dst = u16::from_be_bytes([dh, dl]);
                        if src < GLOBAL_WORDS as u16 && dst < GLOBAL_WORDS as u16 {
                            (Word::Global(src), Word::Global(dst))
                        } else {
                            (self.variable(src as i16)?, self.variable(dst as i16)?)
                        }
                    } else {
                        // An invalid source must win over a missing destination.
                        (
                            self.variable(stream.word()? as i16)?,
                            self.variable(stream.word()? as i16)?,
                        )
                    };
                if opcode == 0x28 {
                    dest = self.indirect(dest)?;
                } else if opcode == 0x29 {
                    src = self.indirect(src)?;
                }
                write = Some((dest, self.read_word(src)));
            }
            0x18 => outcome = Outcome::Idle,
            0x27 => {
                let len = stream.byte()?;
                let code = stream.byte()?;
                let parameters = stream.address;
                stream.address = stream.address.wrapping_add(u16::from(len));
                #[cfg(feature = "extended")]
                {
                    self.exception_bank = self.bank;
                }
                if code != 0 {
                    outcome = Outcome::Exception {
                        code,
                        parameters,
                        len,
                    };
                }
            }
            #[cfg(feature = "extended")]
            0x60..=0x62 | 0x66 | 0x67 => self.audio_step(opcode, &mut stream)?,
            #[cfg(feature = "extended")]
            0x41 | 0x44 | 0x48 | 0x4b => {
                let (w, repeat) = self.dialog_step(opcode, &mut stream, joy0)?;
                write = w;
                if repeat {
                    stream.address = start;
                    outcome = Outcome::Idle;
                }
            }
            #[cfg(feature = "extended")]
            0x70 | 0x71 => {
                if self.camera_step(opcode, &mut stream)? {
                    stream.address = start;
                }
                if opcode == 0x70 {
                    outcome = Outcome::Idle;
                }
            }
            #[cfg(feature = "extended")]
            0x80 | 0x81 => self.projectile_step(opcode, &mut stream)?,
            #[cfg(feature = "extended")]
            0x6c | 0x6d => {
                if self.link_step(opcode, &mut stream)? {
                    stream.address = start;
                    outcome = Outcome::Idle;
                }
            }
            #[cfg(feature = "extended")]
            0x57 | 0x7c | 0x7e => self.palette_step(opcode, &mut stream)?,
            #[cfg(feature = "extended")]
            0x8c | 0x8d => write = Some(self.printer_step(opcode, &mut stream)?),
            #[cfg(feature = "extended")]
            0x36 | 0x38 | 0x39 | 0x46 | 0x47 | 0x4c | 0x4d | 0x4f | 0x50 | 0x56 | 0x5a | 0x5b
            | 0x5e | 0x84 | 0x87 => {
                let (w, repeat) = self.video_step(opcode, &mut stream)?;
                write = w;
                if repeat {
                    outcome = Outcome::Idle;
                    stream.address = start;
                }
            }
            #[cfg(feature = "extended")]
            0x30 | 0x88 | 0x8f..=0x92 => {
                if self.move_actor(opcode, &mut stream)? {
                    stream.address = start;
                }
                outcome = Outcome::Idle;
            }
            #[cfg(feature = "extended")]
            0x68..=0x6b => outcome = self.scene_step(opcode)?,
            #[cfg(feature = "extended")]
            0x5c => {
                let mask = stream.byte()?;
                let value_slot = self.variable(stream.word()? as i16)?;
                let event_slot = self.variable(stream.word()? as i16)?;
                let event = if mask & 1 != 0 && joy0 != self.last_joy {
                    Some((1, joy0))
                } else if mask & 2 != 0 {
                    // The pinned C expression masks with (3 + 1) before
                    // combining the argument's high nibble.
                    self.events
                        .next_music()
                        .map(|data| (2, data & 0xf4))
                        .filter(|(_, value)| *value != 0)
                } else {
                    None
                };
                if let Some((kind, value)) = event {
                    self.store_word(event_slot, kind);
                    write = Some((value_slot, u16::from(value)));
                } else {
                    stream.address = start;
                    outcome = Outcome::Idle;
                }
            }
            #[cfg(feature = "extended")]
            0x2a => {
                let wait = stream.byte()? & 1 != 0;
                if !stream.cart.debug_break(wait) {
                    return Err(Error::UnavailableBreakpoint);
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
            #[cfg(feature = "extended")]
            0x16 | 0x17 => {
                let value = self.read_word(self.variable(stream.word()? as i16)?);
                if opcode == 0x17 {
                    self.terminate_thread(value as u8);
                } else if value >> 8 == 0 {
                    stream.address = start;
                    outcome = Outcome::Idle;
                }
            }
            0x54 => {
                let pad = stream.byte()?;
                let target = self.variable(stream.word()? as i16)?;
                write = Some((target, joypad(pad, joy0)?));
            }
            #[cfg(feature = "extended")]
            _ => write = self.extended_step(opcode, &mut stream)?,
            #[cfg(not(feature = "extended"))]
            _ => return Err(Error::UnsupportedOpcode(opcode)),
        }
        if let Some((word, value)) = write {
            self.store(word, value);
        }
        self.pc = stream.address;
        Ok(observe(
            Step {
                pc: start,
                opcode,
                write,
                outcome,
            },
            self,
        ))
    }

    // Both shared helpers run in the dispatch bank on the native target.
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.dispatch"
    )]
    #[inline(always)]
    fn store(&mut self, word: Word, value: u16) {
        match word {
            #[cfg(feature = "extended")]
            Word::Global(index) if usize::from(index) >= GLOBAL_WORDS => {
                commit_word(self.absolute_mut(index), value)
            }
            Word::Global(index) => commit_word(&mut self.globals[usize::from(index)], value),
            Word::Stack(index) => {
                commit_word(&mut self.active_stack_mut()[usize::from(index)], value)
            }
        }
    }
}

#[cfg_attr(
    all(feature = "native-sm83", target_arch = "sm83"),
    link_section = ".rgb.dispatch"
)]
fn joypad(pad: u8, joy0: u8) -> Result<u16, Error> {
    match pad {
        0 => Ok(u16::from(joy0)),
        1..=3 => Ok(0), // Single-controller DMG fixture.
        _ => Err(Error::InvalidJoypad(pad)),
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
        let address = self.address;
        let value = RomAddress::new(self.bank, address)
            .and_then(|location| self.cart.read_rom(location))
            .ok_or(Error::MissingByte {
                bank: self.bank,
                address,
            })?;
        self.address = address + 1;
        Ok(value)
    }

    fn word(&mut self) -> Result<u16, Error> {
        let bank = self.bank;
        let address = self.address;
        let start = RomAddress::new(bank, address).ok_or(Error::MissingByte { bank, address })?;
        let value = self
            .cart
            .read_rom_be_u16(start)
            .map_err(|address| Error::MissingByte { bank, address })?;
        self.address += 2;
        Ok(value)
    }
}
