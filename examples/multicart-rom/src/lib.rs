#![no_std]

mod input;
mod launch;
mod menu;

// The packer checks every compiled label and function address in this table.
#[repr(C)]
struct Game {
    name: &'static [u8],
    run: fn() -> !,
}

include!(concat!(env!("OUT_DIR"), "/games.rs"));

#[gb_rt::entry]
fn main() -> ! {
    let game = menu::select(&GAMES);
    launch::launch(game)
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    launch::write(0xc9ff, 0xee);
    loop {
        core::hint::spin_loop();
    }
}
