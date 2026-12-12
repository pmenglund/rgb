//! Standalone timing entry point for the extended interpreter.
//! The build script selects this crate root only for the benchmark ROM.
#![no_std]
#![feature(asm_experimental_arch)]

use core::arch::asm;
use core::mem::MaybeUninit;
use core::ptr::{addr_of_mut, read_volatile, write_volatile};
use rgb_target::Mbc5Rom;
use rgb_vm::{native::NativeRuntime, Pass, Vm};

#[no_mangle]
#[link_section = ".text.rrt0"]
static PROGRAM: [u8; 256] = [0; 256];
static mut VM: MaybeUninit<Vm> = MaybeUninit::uninit();
static mut NATIVE: MaybeUninit<NativeRuntime> = MaybeUninit::uninit();
#[no_mangle]
static mut RESULT: u8 = 0;
#[no_mangle]
static mut GLOBAL_7: u16 = 0;
#[no_mangle]
static mut FINISHED: u8 = 0;

#[no_mangle]
#[inline(never)]
extern "C" fn clock_check() {
    unsafe {
        asm!(
            "nop",
            "nop",
            "nop",
            "nop",
            "nop",
            "nop",
            "nop",
            "nop",
            options(nostack)
        )
    }
}

// The host times this call, including bank selection, dispatch and return.
// The global readback below runs outside the measured interval.
#[no_mangle]
#[inline(never)]
unsafe fn extended_pass(vm: &mut Vm, rom: &mut Mbc5Rom) -> u8 {
    // main initializes NATIVE once before the first call and never retains a borrow.
    let runtime = (*addr_of_mut!(NATIVE)).assume_init_mut();
    match runtime.run_cartridge_pass(vm, rom, 0, |_, _| {}) {
        Ok(Pass::Done) => 0,
        Ok(Pass::Idle) => 1,
        Ok(Pass::Busy) => 2,
        Ok(Pass::Exception { .. }) => 3,
        Err(_) => 4,
    }
}

#[gb_rt::entry]
fn main() -> ! {
    // The harness owns the mapper, shadow, VM and native bridge exclusively.
    // Only the fixed test programs in benchmark-extended.py may run here.
    unsafe {
        asm!("di", options(nostack));
        write_volatile(0xff90 as *mut u8, 1);
        let count = 2u16 << read_volatile(0x148 as *const u8);
        let mut rom = Mbc5Rom::claim(0xff90, count).unwrap();
        let vm = Vm::init_in(&mut *addr_of_mut!(VM), 0, PROGRAM.as_ptr() as u16);
        NativeRuntime::init_in(&mut *addr_of_mut!(NATIVE), 0xff90);
        clock_check();
        loop {
            let status = extended_pass(vm, &mut rom);
            write_volatile(addr_of_mut!(RESULT), status);
            write_volatile(addr_of_mut!(GLOBAL_7), vm.globals()[7]);
            if status != 2 {
                write_volatile(addr_of_mut!(FINISHED), 1);
                break;
            }
        }
    }
    loop {
        core::hint::spin_loop();
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        core::hint::spin_loop();
    }
}
