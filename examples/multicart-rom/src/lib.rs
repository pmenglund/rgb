#![no_std]

use rgb_arcade::{Arcade, Exit, GameId};
include!(concat!(env!("OUT_DIR"), "/ids.rs"));

mod input;
mod launch;
mod menu;

// The packer checks every compiled label and function address in this table.
#[repr(C)]
struct Game {
    name: &'static [u8],
    run: fn(&mut Arcade) -> Exit,
}

include!(concat!(env!("OUT_DIR"), "/games.rs"));

#[gb_rt::entry]
fn main() -> ! {
    // Only the selected adapter owns the controls and inspection writer.
    let mut arcade = unsafe { Arcade::new() };
    loop {
        let index = menu::select(&GAMES, &mut arcade);
        if !menu::resume(index, &mut arcade) {
            continue;
        }
        launch::clear();
        arcade.shortcut = Default::default();
        let Exit::Menu = (GAMES[index].run)(&mut arcade);
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    launch::write(0xc9ff, 0xee);
    loop {
        core::hint::spin_loop();
    }
}
