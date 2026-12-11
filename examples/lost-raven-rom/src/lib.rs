#![no_std]
#![feature(asm_experimental_arch)]

mod game;
mod music;
mod video;
mod world;

use game::{Game, Mode};
use music::Music;

// The entry point owns all I/O. Interrupts remain disabled. The world data
// and music run with bank 1 mapped except inside video::transfer.
#[inline(always)]
fn put(address: u16, value: u8) {
    unsafe { core::ptr::write_volatile(address as *mut u8, value) }
}
#[inline(always)]
fn read(address: u16) -> u8 {
    unsafe { core::ptr::read_volatile(address as *const u8) }
}

fn buttons() -> u8 {
    put(0xff00, 0x20);
    read(0xff00);
    read(0xff00);
    let d = read(0xff00);
    put(0xff00, 0x10);
    read(0xff00);
    read(0xff00);
    read(0xff00);
    let b = read(0xff00);
    put(0xff00, 0x30);
    !(d & 15 | b << 4)
}

// A read-only view for replay tools. Publish a sequence byte last, before
// waiting for VBlank. The program never consumes a value from this region.
fn publish(g: &Game, seq: u8) {
    put(0xc200, g.mode as u8);
    put(0xc201, g.realm);
    put(0xc202, g.room);
    put(0xc203, g.x);
    put(0xc204, g.y);
    put(0xc205, g.hearts);
    put(0xc206, g.lives);
    put(0xc207, g.runes);
    put(0xc208, g.checkpoint as u8);
    put(0xc209, g.continued as u8);
    put(0xc20a, g.time);
    put(0xc20b, g.shield);
    put(0xc20c, g.magic);
    put(0xc20d, g.glide as u8);
    put(0xc20e, g.grounded as u8);
    put(0xc20f, g.lifted as u8);
    put(0xc210, g.defeated as u8);
    put(0xc211, seq);
}

#[gb_rt::entry]
fn main() -> ! {
    use Mode::*;
    let mut g = Game::new();
    let mut song = Music::new();
    video::setup();
    video::load(&g);
    song.start(3);
    let mut seq = 0u8;
    loop {
        let old = g.mode;
        let scene = g.scene();
        let health = g.hearts;
        let lives = g.lives;
        let runes = g.runes;
        let held = buttons();
        g.tick(held);
        if old != g.mode || scene != g.scene() {
            video::load(&g);
            if old != g.mode {
                match g.mode {
                    Title => song.start(3),
                    Play if old == Pause => song.pause(false),
                    Play => song.start(g.realm),
                    Pause => song.pause(true),
                    Victory => song.finish(g.realm),
                    Over => song.game_over(),
                    _ => (),
                }
            }
        }
        if g.mode == Play && old == Play {
            if g.runes != runes {
                song.pickup(g.parts());
            } else if g.lives < lives || g.hearts < health {
                song.hurt();
            } else if g.magic == 30 {
                song.cast();
            }
        }
        song.tick();
        seq = seq.wrapping_add(1);
        video::sprites(&g, held, seq);
        publish(&g, seq);
        video::present(&g);
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    put(0xc2ff, 0xee);
    loop {
        core::hint::spin_loop();
    }
}
