#![no_std]
#![cfg_attr(rgb_inspect, feature(used_with_arg))]

mod game;
#[cfg(rgb_inspect)]
mod inspection;

use rgb_game::Screen;
use rgb_target::Dmg;

use gb_bank::*;

mod art {
    use gb_bank::*;
    bank::module!(1);
    #[bank]
    pub static TILES: [u8; include_bytes!("../assets/tiles.bin").len()] =
        *include_bytes!("../assets/tiles.bin");
}
mod levels {
    use crate::game::World;
    use gb_bank::*;
    bank::module!(2);
    #[bank]
    pub static WORLD: World = World {
        maps: *include_bytes!("../assets/cells.bin"),
        data: *include_bytes!("../assets/objects.bin"),
    };
}

#[bank::main]
pub fn main() -> ! {
    // Claim the display once. Tile bytes are copied into VRAM while mapped.
    let mut screen = None;
    art::TILES.there(|tiles| screen = Some(Screen::new(unsafe { Dmg::claim() }, tiles)));
    levels::WORLD.there(|world| run(screen.unwrap(), world))
}

fn run(mut screen: Screen<Dmg>, world: &game::World) -> ! {
    #[cfg(rgb_inspect)]
    screen.on_room_load(inspection::suspend);
    let mut game = game::Room::new(world);
    let (mut file, checkpoint) = screen.open_save_migrating(2, 1, |old| {
        // The ten original decks retain their v1 ordinal as their permanent ID.
        (old[0] < 10).then_some(old)
    });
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
