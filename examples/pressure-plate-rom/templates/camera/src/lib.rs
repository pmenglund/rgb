#![no_std]
#![cfg_attr(rgb_inspect, feature(used_with_arg))]

mod game;
#[cfg(rgb_inspect)]
mod inspection;

use rgb_game::Screen;
use rgb_target::Dmg;

#[gb_rt::entry]
pub fn main() -> ! {
    // This cartridge exclusively owns the joypad and LCD. Interrupts are off.
    let mut screen = Screen::new(
        unsafe { Dmg::claim() }.for_scrolling(),
        include_bytes!("../assets/tiles.bin"),
    );
    let mut game = game::Room::new(&mut screen);
    game.draw(&mut screen);
    screen.present();
    #[cfg(rgb_inspect)]
    let mut update = 0u16;
    loop {
        #[cfg(rgb_inspect)]
        let frame = inspection::capture(&game, update);
        game.step(&mut screen);
        game.draw(&mut screen);
        screen.present();
        #[cfg(rgb_inspect)]
        {
            // Publish the state of the picture that just finished scanning out.
            if update != 0 {
                inspection::publish(frame);
            }
            update = update.wrapping_add(1);
        }
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        core::hint::spin_loop();
    }
}
