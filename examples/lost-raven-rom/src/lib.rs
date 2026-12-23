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

// The compact VM occupies low WRAM in the collection. Keep all fixed
// scratch addresses together and the sprite DMA source page aligned.
const SHADOW: u16 = if cfg!(feature = "multicart") {
    0xc800
} else {
    0xc100
};
const STATE: u16 = SHADOW + 0x100;

// A read-only view for replay tools. Publish a sequence byte last, before
// waiting for VBlank. The program never consumes a value from this region.
fn publish(g: &Game, seq: u8) {
    put(STATE, g.mode as u8);
    put(STATE + 1, g.realm);
    put(STATE + 2, g.room);
    put(STATE + 3, g.x);
    put(STATE + 4, g.y);
    put(STATE + 5, g.hearts);
    put(STATE + 6, g.lives);
    put(STATE + 7, g.runes);
    put(STATE + 8, g.checkpoint as u8);
    put(STATE + 9, g.continued as u8);
    put(STATE + 10, g.time);
    put(STATE + 11, g.shield);
    put(STATE + 12, g.magic);
    put(STATE + 13, g.glide as u8);
    put(STATE + 14, g.grounded as u8);
    put(STATE + 15, g.lifted as u8);
    put(STATE + 16, g.defeated as u8);
    put(STATE + 17, seq);
}

#[cfg(feature = "multicart")]
pub use main as run;

// A wrapper changes the standalone program's pinned machine code.
// Expand the same loop directly in the appropriate entry function.
macro_rules! entry {
    ($arcade:ident, $body:block) => {
        #[cfg(not(feature = "multicart"))]
        #[gb_rt::entry]
        pub fn main() -> ! $body
        #[cfg(feature = "multicart")]
        pub fn main($arcade: &mut rgb_arcade::Arcade) -> rgb_arcade::Exit $body
    };
}

entry!(arcade, {
    use Mode::*;
    let mut g = Game::new();
    let mut song = Music::new();
    video::setup();
    #[cfg(feature = "multicart")]
    {
        g.restore(arcade.progress());
        video::load(&g, arcade);
        song.start(if g.mode == Play { g.realm } else { 3 });
    }
    #[cfg(not(feature = "multicart"))]
    {
        video::load(&g);
        song.start(3);
    }
    let mut seq = 0u8;
    loop {
        let old = g.mode;
        let scene = g.scene();
        let health = g.hearts;
        let lives = g.lives;
        let runes = g.runes;
        let held = buttons();
        #[cfg(feature = "multicart")]
        let Some(held) = arcade.shortcut.input(held) else {
            return rgb_arcade::Exit::Menu;
        };
        #[cfg(feature = "multicart")]
        let visible = observation(&g);
        g.tick(held);
        #[cfg(feature = "multicart")]
        if old == g.mode
            && scene == g.scene()
            && g.mode == Play
            && (g.runes != runes || g.lives != lives || g.checkpoint != visible.checkpoint)
        {
            arcade.store(g.progress());
        }
        if old != g.mode || scene != g.scene() {
            video::load(
                &g,
                #[cfg(feature = "multicart")]
                arcade,
            );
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
        #[cfg(feature = "multicart")]
        let capture = arcade.raven(if old != g.mode || scene != g.scene() {
            observation(&g)
        } else {
            visible
        });
        video::present(
            &g,
            #[cfg(feature = "multicart")]
            capture,
        );
    }
});

#[cfg(feature = "multicart")]
fn observation(g: &Game) -> rgb_arcade::Raven {
    rgb_arcade::Raven {
        active: true,
        mode: g.mode as u8,
        realm: g.realm,
        room: g.room,
        x: g.x,
        y: g.y,
        grounded: g.grounded,
        glide: g.glide,
        hearts: g.hearts,
        lives: g.lives,
        checkpoint: g.checkpoint,
        runes: g.runes,
        score: g.runes.count_ones() as u8,
    }
}

#[cfg(not(feature = "multicart"))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    put(STATE + 0xff, 0xee);
    loop {
        core::hint::spin_loop();
    }
}
