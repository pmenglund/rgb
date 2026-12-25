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
        unsafe { Dmg::claim() },
        include_bytes!("../assets/tiles.bin"),
    );
    #[cfg(rgb_inspect)]
    screen.on_room_load(inspection::suspend);
    let mut game = game::Room::new();
    let (mut file, checkpoint) = screen.open_save(1);
    if let Some(saved) = checkpoint {
        game.restore(saved);
    }
    game.draw(&mut screen);
    let _initial_load = screen.present();
    #[cfg(rgb_inspect)]
    let mut update = 0u16;
    #[cfg(rgb_inspect)]
    let mut first_scanout = _initial_load;
    loop {
        #[cfg(rgb_inspect)]
        let frame = inspection::capture(&game, update);
        game.step(&mut screen, &mut file);
        game.draw(&mut screen);
        let _restarted = screen.present();
        #[cfg(rgb_inspect)]
        {
            if !_restarted && !first_scanout {
                inspection::publish(frame);
            }
            first_scanout = _restarted;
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
