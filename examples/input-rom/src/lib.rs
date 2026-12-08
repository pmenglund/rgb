#![no_std]

use core::ptr::{read_volatile, write_volatile};

const JOYP: u16 = 0xff00;
const LCDC: u16 = 0xff40;
const LY: u16 = 0xff44;
const MAP: u16 = 0x9800;
const ROW: u16 = MAP + 8 * 32;

fn read(address: u16) -> u8 {
    // Only the mapped hardware registers below are read.
    unsafe { read_volatile(address as *const u8) }
}

fn write(address: u16, value: u8) {
    // Each caller selects a mapped register or VRAM byte owned by this cartridge.
    unsafe { write_volatile(address as *mut u8, value) }
}

fn next_vblank() {
    while read(LY) >= 144 {}
    while read(LY) < 144 {}
}

// Keep the actual gameplay VRAM store identifiable in the linked cartridge.
#[inline(never)]
#[no_mangle]
extern "C" fn rgb_write_cell(column: u8, tile: u8) {
    write(ROW + u16::from(column), tile);
}

#[gb_rt::entry]
fn main() -> ! {
    if read(LCDC) & 0x80 != 0 {
        next_vblank();
    }
    write(LCDC, 0);
    for offset in 0..1024 {
        write(MAP + offset, 0);
    }
    for offset in 0..16 {
        write(0x8000 + offset, 0);
        write(0x8010 + offset, 0xff);
    }
    write(0xff42, 0); // scroll Y
    write(0xff43, 0); // scroll X
    write(0xff47, 0xe4); // Identity DMG background palette.
    let mut column = 9;
    write(ROW + u16::from(column), 1);
    write(LCDC, 0x91); // Background on, tile data at $8000 and map at $9800.
    let mut previous = 0;
    loop {
        next_vblank();
        write(JOYP, 0x20); // Select the active-low direction group for this sample.
        let _ = read(JOYP); // Allow the selected lines to settle.
        let _ = read(JOYP);
        let held = !read(JOYP) & 3;
        let pressed = held & !previous;
        previous = held;
        let next = match pressed {
            1 if column < 19 => column + 1,
            2 if column > 0 => column - 1,
            _ => column,
        };
        if next != column {
            rgb_write_cell(column, 0);
            rgb_write_cell(next, 1);
            column = next;
        }
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        core::hint::spin_loop();
    }
}
