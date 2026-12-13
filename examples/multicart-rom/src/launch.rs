use super::Game;

// The launcher owns these registers until it calls the game's entry point.
// Interrupts remain disabled from gb-rt startup until the game enables them.
#[inline(always)]
pub(super) fn write(address: u16, value: u8) {
    unsafe { core::ptr::write_volatile(address as *mut u8, value) }
}

#[inline(always)]
pub(super) fn read(address: u16) -> u8 {
    unsafe { core::ptr::read_volatile(address as *const u8) }
}

pub(super) fn vblank() {
    while read(0xff44) >= 144 {}
    while read(0xff44) < 144 {}
}

pub(super) fn clear() {
    if read(0xff40) & 0x80 != 0 {
        vblank();
    }
    write(0xff40, 0);
    write(0xffff, 0);
    write(0xff26, 0);
    write(0xc9ff, 0); // Panic marker is outside the zero-initialized globals.
    write(0x3000, 0);
    write(0x2000, 1);
    write(0xff42, 0);
    write(0xff43, 0);
    write(0xff4a, 0);
    write(0xff4b, 7);
    for address in 0xfe00..0xfea0 {
        write(address, 0);
    }
    // Clear attributes before either monochrome game draws a new tile map.
    write(0xff4f, 1);
    for address in 0x9800..0x9c00 {
        write(address, 0);
    }
    write(0xff4f, 0);
    write(0xff68, 0x80);
    for color in [0x7fffu16, 0x56b5, 0x294a, 0] {
        for byte in color.to_le_bytes() {
            write(0xff69, byte);
        }
    }
    write(0xff0f, 0);
}

pub(super) fn launch(game: &Game) -> ! {
    clear();
    (game.run)()
}
