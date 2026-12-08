//! Native cartridge execution using the pinned GBVM SDCC oldcall ABI.
use super::{Cartridge, Error, Outcome, Pass, Step, Stream, Vm, Word, STACK_WORDS};
use core::ptr::{addr_of, read_volatile, write_volatile};

core::arch::global_asm!(include_str!("native.s"));

// These scratch locations bridge LLVM's register ABI and SDCC's stack ABI.
// Access is exclusive for the duration of run_cartridge_pass.
#[no_mangle]
static mut rgb_native_ctx: u16 = 0;
#[no_mangle]
static mut rgb_native_fn: u16 = 0;
#[no_mangle]
static mut rgb_native_frame: u16 = 0;
#[no_mangle]
static mut rgb_native_flag: u8 = 0;

extern "C" {
    fn rgb_native_inline();
    fn rgb_native_call();
    fn rgb_native_invoke();
}

/// A single persistent, byte-packed SCRIPT_CTX and GBDK bank shadow address.
pub struct NativeRuntime {
    context: [u8; 19],
    bank_shadow: *mut u8,
}

impl NativeRuntime {
    pub const fn new(bank_shadow: u16) -> Self {
        Self {
            context: [0; 19],
            bank_shadow: bank_shadow as *mut u8,
        }
    }

    /// Start a new script and discard native state from any previous invocation.
    pub fn reset(&mut self, vm: &mut Vm, bank: u8, pc: u16) {
        self.context = [0; 19];
        vm.reset(bank, pc);
    }

    fn word(&self, offset: usize) -> u16 {
        u16::from_le_bytes([self.context[offset], self.context[offset + 1]])
    }

    fn set_word(&mut self, offset: usize, value: u16) {
        self.context[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
    }

    #[inline(always)]
    unsafe fn select_bank(&self, bank: u8) {
        write_volatile(self.bank_shadow, bank);
        write_volatile(0x2000 as *mut u8, bank);
    }

    // A call may replace the upper window while the ordinary interpreter
    // lives there. Switch, execute and restore entirely within fixed ROM.
    #[inline(never)]
    #[link_section = ".text.rrt0"]
    unsafe fn call_selected(&self, opcode: u8, bank: u8) {
        let saved = read_volatile(self.bank_shadow);
        self.select_bank(bank);
        match opcode {
            0x1b => rgb_native_inline(),
            0x2d => rgb_native_call(),
            _ => rgb_native_invoke(),
        }
        self.select_bank(saved);
    }

    /// Execute one scheduler pass, including original native cartridge routines.
    ///
    /// # Safety
    /// All reachable code and addresses must be trusted and linked for this
    /// cartridge's memory map, including its GBDK bank shadow. The caller owns
    /// the mapper, context, VM and bridge scratch exclusively across execution.
    /// The bridge and its caller must reside in fixed ROM. Keep the VM and
    /// runtime at stable addresses while cartridge code retains pointers.
    pub unsafe fn run_cartridge_pass(
        &mut self,
        vm: &mut Vm,
        cart: &mut impl Cartridge,
        joy0: u8,
        mut observe: impl FnMut(Step, &Vm),
    ) -> Result<Pass, Error> {
        let result = vm.schedule(|vm| self.step(vm, cart, joy0), &mut observe)?;
        if result == Pass::Idle {
            vm.last_joy = joy0;
        }
        Ok(result)
    }

    unsafe fn step(
        &mut self,
        vm: &mut Vm,
        cart: &mut impl Cartridge,
        joy0: u8,
    ) -> Result<Step, Error> {
        let pc = vm.pc;
        let opcode = match vm.step(cart, joy0) {
            Err(Error::UnsupportedOpcode(opcode @ (0x0d | 0x1b | 0x2d))) => opcode,
            result => return result,
        };
        let mut stream = Stream {
            cart,
            address: pc.wrapping_add(1),
            bank: vm.bank,
        };
        let mut nparams = 0;
        let frame = if opcode == 0x0d {
            let idx = stream.word()? as i16;
            let frame = match vm.variable(idx)? {
                Word::Global(i) => vm.globals.as_mut_ptr().add(i.into()),
                Word::Stack(i) => vm.stack.as_mut_ptr().add(i.into()),
            };
            nparams = stream.byte()?;
            frame as u16
        } else {
            0
        };
        let (function, bank) = if opcode == 0x1b {
            (stream.address, vm.bank)
        } else {
            (stream.word()?, stream.byte()?)
        };
        let base = vm.stack.as_mut_ptr() as u16;
        self.set_word(0, stream.address);
        self.context[2] = vm.bank;
        self.set_word(8, base + u16::from(vm.depth) * 2);
        self.set_word(10, base);
        self.context[12] = 1;
        self.context[16] = 0;
        self.context[17] = vm.lock_count;
        let start = self.word(5) != function || self.context[7] != bank;
        if opcode == 0x0d {
            self.set_word(5, function);
            self.context[7] = bank;
        }
        rgb_native_ctx = self.context.as_mut_ptr() as u16;
        rgb_native_fn = function;
        rgb_native_frame = frame;
        rgb_native_flag = if opcode == 0x0d {
            u8::from(start)
        } else {
            bank
        };
        self.call_selected(opcode, bank);
        let sp = self.word(8);
        let delta = sp.checked_sub(base).ok_or(Error::StackUnderflow)?;
        if delta > STACK_WORDS as u16 * 2 || delta % 2 != 0 {
            return Err(Error::StackOverflow);
        }
        vm.depth = (delta / 2) as u8;
        vm.pc = self.word(0);
        vm.bank = self.context[2];
        vm.lock_count = self.context[17];
        if opcode == 0x0d {
            if read_volatile(addr_of!(rgb_native_flag)) != 0 {
                vm.depth = vm.pop_count(nparams)?;
                self.set_word(5, 0);
                self.context[7] = 0;
            } else {
                vm.pc = vm.pc.wrapping_sub(7);
            }
        }
        let outcome = if self.context[16] != 0 {
            Outcome::Idle
        } else {
            Outcome::Continue
        };
        Ok(Step {
            pc,
            opcode,
            write: None,
            outcome,
        })
    }
}
