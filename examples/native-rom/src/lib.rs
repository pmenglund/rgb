#![no_std]
use core::ptr::{addr_of_mut, read_volatile, write_volatile};
use rgb_hal::{Cartridge, RomAddress};
use rgb_target::Mbc5Rom;
use rgb_vm::{native::NativeRuntime, Pass, Vm};

#[no_mangle]
static NATIVE_PROGRAM: [u8; 256] = [0; 256];
#[no_mangle]
static mut NATIVE_STATE: u8 = 0;
#[no_mangle]
static mut NATIVE_RECORD: [u16; 9] = [0; 9];
#[no_mangle]
static mut NATIVE_PASS: u8 = 0;
static mut VM: Vm = Vm::new(0, 0);
static mut NATIVE: NativeRuntime = NativeRuntime::new(0xff90);

struct Rom {
    memory: Mbc5Rom,
    frame: u16,
}
impl Cartridge for Rom {
    fn frame_counter(&self) -> Option<u16> {
        Some(self.frame)
    }
    fn read_rom(&mut self, address: RomAddress) -> Option<u8> {
        self.memory.read_rom(address)
    }
}

#[no_mangle]
#[inline(never)]
extern "C" fn native_publish() {
    unsafe {
        write_volatile(addr_of_mut!(NATIVE_STATE), 1);
    }
}

#[inline(never)]
#[no_mangle]
extern "C" fn native_pass_end() {
    unsafe {
        write_volatile(addr_of_mut!(NATIVE_STATE), 4);
    }
}

#[gb_rt::entry]
fn main() -> ! {
    unsafe {
        let vm = &mut *addr_of_mut!(VM);
        let native = &mut *addr_of_mut!(NATIVE);
        native.reset(vm, 0, NATIVE_PROGRAM.as_ptr() as u16);
        let mut pass = 0;
        let banks = 2u16 << read_volatile(0x148 as *const u8);
        let mut rom = Rom {
            memory: Mbc5Rom::claim(0xff90, banks).unwrap(),
            frame: 0,
        };
        loop {
            let result = native.run_cartridge_pass(vm, &mut rom, 0, |step, state| {
                write_volatile(
                    addr_of_mut!(NATIVE_RECORD),
                    [
                        step.pc,
                        step.opcode as u16,
                        state.pc(),
                        state.bank() as u16,
                        state.stack().as_ptr() as u16,
                        state.stack().len() as u16,
                        state.globals().as_ptr() as u16,
                        pass,
                        u16::from(state.lock_count()),
                    ],
                );
                native_publish();
            });
            let code = match result {
                Ok(Pass::Done) => 0,
                Ok(Pass::Idle) => 1,
                Ok(Pass::Busy) => 2,
                _ => fail(),
            };
            write_volatile(addr_of_mut!(NATIVE_PASS), code);
            native_pass_end();
            match result {
                Ok(Pass::Done) => break,
                Ok(Pass::Idle) => {
                    rom.frame = rom.frame.wrapping_add(1);
                    pass += 1;
                }
                Ok(Pass::Busy) => pass += 1,
                _ => fail(),
            }
        }
        write_volatile(addr_of_mut!(NATIVE_STATE), 2);
    }
    loop {
        core::hint::spin_loop();
    }
}

fn fail() -> ! {
    unsafe {
        write_volatile(addr_of_mut!(NATIVE_STATE), 3);
    }
    loop {
        core::hint::spin_loop();
    }
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    fail()
}
