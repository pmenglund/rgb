#![no_std]
#![feature(asm_experimental_arch)]

#[cfg(rgb_inspect)]
mod inspection;

use core::ptr::{read_volatile, write_volatile};
use rgb_hal::FrameIo;
use rgb_target::Dmg;

// The cartridge exclusively owns these mapped registers, video RAM and OAM.
fn put(address: u16, byte: u8) {
    unsafe { write_volatile(address as *mut u8, byte) }
}

fn read(address: u16) -> u8 {
    unsafe { read_volatile(address as *const u8) }
}

fn setup() {
    while read(0xff44) >= 144 {}
    while read(0xff44) < 144 {}
    put(0xff40, 0);
    for i in 0..160 {
        put(0xfe00 + i, 0);
    }
    // Tiles 0..3 are solid shades. The window uses black and white stripes.
    for tile in 0..4u8 {
        for y in 0..8 {
            let row = 0x8000 + u16::from(tile) * 16 + 2 * y;
            put(row, if tile & 1 != 0 { 255 } else { 0 });
            put(row + 1, if tile & 2 != 0 { 255 } else { 0 });
        }
    }
    for i in 0..1024 {
        put(
            0x9800 + i,
            if cfg!(diagnostic = "window") {
                1 + (i as u8 & 1)
            } else {
                0
            },
        );
        put(0x9c00 + i, if i & 1 == 0 { 3 } else { 0 });
    }
    put(0xff42, 0);
    put(0xff43, 0);
    put(0xff47, 0xe4);
    put(0xff48, 0xe4);
}

#[cfg(diagnostic = "sprites")]
fn scene(active: bool) -> u8 {
    // The second object begins farther left. At an equal X, OAM entry 0 wins.
    for (i, v) in [80, 84, 2, 0, 80, if active { 84 } else { 80 }, 3, 0]
        .into_iter()
        .enumerate()
    {
        put(0xfe00 + i as u16, v);
    }
    put(0xff40, 0x93);
    if active {
        2
    } else {
        3
    }
}

#[cfg(diagnostic = "window")]
fn scene(active: bool) -> u8 {
    let scroll = if active { 5 } else { 1 };
    put(0xff43, scroll);
    put(0xff4a, 48);
    put(0xff4b, if active { 71 } else { 87 });
    put(0xff40, 0xf1);
    scroll
}

#[cfg(diagnostic = "interrupts")]
fn scene(active: bool) -> u8 {
    put(0x9800, if active { 3 } else { 1 });
    put(0xff40, 0x91);
    u8::from(active)
}

#[cfg(diagnostic = "banks")]
fn scene(active: bool) -> u8 {
    put(0x2000, if active { 3 } else { 2 });
    let marker = read(0x4000);
    put(0x9800, marker);
    put(0xff40, 0x91);
    marker
}

#[gb_rt::entry]
fn main() -> ! {
    let mut port = unsafe { Dmg::claim() };
    setup();
    let mut value = scene(false);
    #[cfg(diagnostic = "interrupts")]
    unsafe {
        // gb-rt supplies the VBlank RETI. Only this interrupt wakes HALT.
        put(0xff0f, 0);
        put(0xffff, 1);
        core::arch::asm!("ei", options(nostack));
    }
    let mut update = 0u16;
    loop {
        if cfg!(diagnostic = "interrupts") {
            unsafe {
                core::arch::asm!("halt", "nop", options(nostack));
            }
        } else {
            port.end_frame(&[]);
        }
        core::hint::black_box(value);
        #[cfg(rgb_inspect)]
        inspection::publish(update, value);
        #[cfg(diagnostic = "interrupts")]
        let next = update & 1 == 0;
        #[cfg(not(diagnostic = "interrupts"))]
        let next = port.joypad() & 1 != 0;
        value = scene(next);
        update = update.wrapping_add(1);
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        core::hint::spin_loop();
    }
}
