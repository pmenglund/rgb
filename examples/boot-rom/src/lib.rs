#![no_std]

use core::ptr::{read_volatile, write_volatile};

// Reserved work RAM in this standalone fixture. The emulator writes the
// challenge byte. Only the cartridge writes the reply and ready marker.
const CHALLENGE: *const u8 = 0xc100 as *const u8;
const REPLY: *mut u8 = 0xc101 as *mut u8;
const READY: *mut u8 = 0xc102 as *mut u8;

#[gb_rt::entry]
fn main() -> ! {
    // SAFETY: the three addresses are distinct bytes of cartridge-accessible
    // work RAM, reserved for this test. Volatile accesses expose each exchange.
    unsafe {
        write_volatile(READY, 0x51);
        loop {
            write_volatile(REPLY, read_volatile(CHALLENGE) ^ 0xa5);
        }
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        core::hint::spin_loop();
    }
}
