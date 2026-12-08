#![no_std]
#![feature(asm_experimental_arch)]

use core::arch::asm;
use core::ptr::{addr_of, addr_of_mut, read_volatile, write_volatile};
use rgb_hal::FrameIo;
use rgb_target::{Dmg, FixedScript};
use rgb_vm::{Pass, Vm};

const fn program<const N: usize>(chunk: &[u8], count: usize, tail: &[u8]) -> [u8; N] {
    let mut bytes = [0; N];
    let mut index = 0;
    while index < chunk.len() * count {
        bytes[index] = chunk[index % chunk.len()];
        index += 1;
    }
    let mut j = 0;
    while j < tail.len() {
        bytes[index + j] = tail[j];
        j += 1;
    }
    bytes
}

#[no_mangle]
static STOP: [u8; 1] = [0];
#[no_mangle]
static COPY: [u8; 81] = program(&[1, 0x12, 0x34, 0x13, 0xff, 0xff, 0, 7, 2, 1], 8, &[0]);
#[no_mangle]
static INPUT: [u8; 10] = [0x54, 0, 0, 7, 0x18, 0x54, 0, 0, 7, 0];
#[no_mangle]
static STACK: [u8; 99] = program(&[1, 0x12, 0x34], 32, &[2, 32, 0]);
#[no_mangle]
static mut B02_STATE: u8 = 0;
#[no_mangle]
static mut B02_CASE: u8 = 0;
#[no_mangle]
static mut B02_RESULT: u8 = 0;
#[no_mangle]
static mut B02_GLOBAL: u16 = 0;
static mut VM: Vm = Vm::new(0, 0);

#[no_mangle]
#[inline(never)]
extern "C" fn b02_clock() {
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
    };
}

#[no_mangle]
#[inline(never)]
fn b02_pass(vm: &mut Vm, script: &mut FixedScript<'_>, pad: u8) -> u8 {
    match vm.run_pass(script, pad, |_, _| {}) {
        Ok(Pass::Done) => 0,
        Ok(Pass::Idle) => 1,
        Ok(Pass::Busy) => 2,
        _ => 3,
    }
}

fn wait() {
    unsafe {
        write_volatile(addr_of_mut!(B02_STATE), 1);
        while read_volatile(addr_of!(B02_STATE)) == 1 {}
    }
}

#[gb_rt::entry]
fn main() -> ! {
    wait();
    let case = unsafe { read_volatile(addr_of!(B02_CASE)) };
    let bytes: &[u8] = match case {
        0 => &STOP,
        1 => &COPY,
        2 => &INPUT,
        3 => &STACK,
        _ => panic!(),
    };
    let mut script = FixedScript::linked(bytes).unwrap();
    let vm = unsafe { &mut *addr_of_mut!(VM) };
    vm.reset(0, script.origin());
    let mut dmg = unsafe { Dmg::claim() };
    unsafe { write_volatile(0xffff as *mut u8, 1) };
    b02_clock();
    loop {
        let pad = dmg.joypad();
        unsafe { asm!("di", options(nostack)) };
        let result = b02_pass(vm, &mut script, pad);
        unsafe {
            write_volatile(addr_of_mut!(B02_RESULT), result);
            asm!("ei", options(nostack));
            write_volatile(addr_of_mut!(B02_GLOBAL), vm.globals()[7]);
        }
        match result {
            1 => {
                wait();
                dmg.end_frame(&[]);
            }
            2 => {}
            _ => break,
        }
    }
    unsafe { write_volatile(addr_of_mut!(B02_STATE), 2) };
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
