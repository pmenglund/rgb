//! Native cartridge execution using the pinned GBVM SDCC oldcall ABI.
use super::{Cartridge, Error, Outcome, Pass, Step, Stream, Vm, STACK_WORDS};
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

/// Persistent, byte-packed SCRIPT_CTX records and GBDK bank shadow address.
pub struct NativeRuntime {
    contexts: [[u8; 19]; super::threads::CONTEXTS],
    current: usize,
    bank_shadow: *mut u8,
}

impl NativeRuntime {
    pub const fn new(bank_shadow: u16) -> Self {
        Self {
            contexts: [[0; 19]; super::threads::CONTEXTS],
            current: 0,
            bank_shadow: bank_shadow as *mut u8,
        }
    }

    /// Initialize a stable WRAM allocation without a full context image
    /// in fixed ROM or a temporary copy on the CPU stack.
    pub fn init_in(storage: &mut core::mem::MaybeUninit<Self>, bank_shadow: u16) -> &mut Self {
        // SAFETY: All fields are integers, byte arrays or a nullable raw
        // pointer. Keep the pattern exhaustive so new fields require review
        // of this all-zero representation before borrowing the runtime.
        let runtime = unsafe {
            storage.as_mut_ptr().write_bytes(0, 1);
            storage.assume_init_mut()
        };
        let Self {
            contexts: _,
            current: _,
            bank_shadow: shadow,
        } = runtime;
        *shadow = bank_shadow as *mut u8;
        runtime
    }

    /// Start a new script and discard native state from any previous invocation.
    pub fn reset(&mut self, vm: &mut Vm, bank: u8, pc: u16) {
        self.contexts.fill([0; 19]);
        vm.reset(bank, pc);
    }

    fn word(&self, offset: usize) -> u16 {
        u16::from_le_bytes([
            self.contexts[self.current][offset],
            self.contexts[self.current][offset + 1],
        ])
    }

    fn set_word(&mut self, offset: usize, value: u16) {
        self.contexts[self.current][offset..offset + 2].copy_from_slice(&value.to_le_bytes());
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
        observe: impl FnMut(Step, &Vm),
    ) -> Result<Pass, Error> {
        self.trace_cartridge_pass(vm, cart, joy0, |_| {}, observe)
    }

    /// Run a pass with observations immediately before and after dispatch.
    ///
    /// # Safety
    /// The ownership and cartridge ABI requirements of `run_cartridge_pass` apply.
    #[inline(never)]
    #[link_section = ".text.rrt0"]
    pub unsafe fn trace_cartridge_pass(
        &mut self,
        vm: &mut Vm,
        cart: &mut impl Cartridge,
        joy0: u8,
        mut before: impl FnMut(&Vm),
        mut observe: impl FnMut(Step, &Vm),
    ) -> Result<Pass, Error> {
        // Select the dispatch bank here in fixed ROM. Keep the result in
        // this frame and restore the mapper before propagating any error.
        let saved = read_volatile(self.bank_shadow);
        if saved != 1 {
            self.select_bank(1);
        }
        let result = vm.schedule(|vm| {
            before(vm);
            match vm.dispatch(cart, joy0, |step, vm| {
                observe(step, vm);
                step.outcome
            }) {
                Err(Error::UnsupportedOpcode(op @ (0x0d | 0x1b | 0x2d))) => {
                    let step = self.call_native(vm, cart, op)?;
                    observe(step, vm);
                    Ok(step.outcome)
                }
                result => result,
            }
        });
        if saved != 1 {
            self.select_bank(saved);
        }
        if let Ok(Pass::Idle) = result {
            vm.end_input_frame(joy0);
        }
        result
    }

    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.dispatch"
    )]
    #[inline(never)]
    unsafe fn call_native(
        &mut self,
        vm: &mut Vm,
        cart: &mut impl Cartridge,
        opcode: u8,
    ) -> Result<Step, Error> {
        let pc = vm.pc;
        let mut stream = Stream {
            cart,
            address: pc.wrapping_add(1),
            bank: vm.bank,
        };
        let mut nparams = 0;
        let frame = if opcode == 0x0d {
            let idx = stream.word()? as i16;
            let idx = vm.absolute_index(vm.variable(idx)?);
            let frame = vm.absolute_mut(idx) as *mut u16;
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
        self.current = usize::from(vm.context_id() - 1);
        if vm.take_native_fresh() {
            self.contexts[self.current] = [0; 19];
        }
        let (next, handle) = vm.native_links();
        let next_ptr = if next == 0 {
            0
        } else {
            self.contexts[usize::from(next - 1)].as_mut_ptr() as u16
        };
        self.set_word(3, next_ptr);
        self.set_word(13, handle.map(|idx| vm.handle_address(idx)).unwrap_or(0));
        let base = vm.active_stack_mut().as_mut_ptr() as u16;
        self.set_word(0, stream.address);
        self.contexts[self.current][2] = vm.bank;
        self.set_word(8, base + u16::from(vm.depth) * 2);
        self.set_word(10, base);
        self.contexts[self.current][12] = vm.context_id();
        self.contexts[self.current][16] = 0;
        self.contexts[self.current][18] = vm.thread_flags();
        self.contexts[self.current][17] = vm.lock_count;
        let start = self.word(5) != function || self.contexts[self.current][7] != bank;
        if opcode == 0x0d {
            self.set_word(5, function);
            self.contexts[self.current][7] = bank;
        }
        rgb_native_ctx = self.contexts[self.current].as_mut_ptr() as u16;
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
        vm.set_thread_flags(self.contexts[self.current][18]);
        vm.pc = self.word(0);
        vm.bank = self.contexts[self.current][2];
        vm.threads.locks = vm
            .threads
            .locks
            .wrapping_sub(vm.lock_count)
            .wrapping_add(self.contexts[self.current][17]);
        if self.contexts[self.current][15] != 0 {
            vm.terminate_thread(vm.context_id());
        }
        vm.lock_count = self.contexts[self.current][17];
        if opcode == 0x0d {
            if read_volatile(addr_of!(rgb_native_flag)) != 0 {
                vm.depth = vm.pop_count(nparams)?;
                self.set_word(5, 0);
                self.contexts[self.current][7] = 0;
            } else {
                vm.pc = vm.pc.wrapping_sub(7);
            }
        }
        let outcome = if self.contexts[self.current][16] != 0 {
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
