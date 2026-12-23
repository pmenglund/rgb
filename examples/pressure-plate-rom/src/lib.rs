#![no_std]
#![cfg_attr(all(rgb_inspect, not(rgb_inspect_named)), feature(used_with_arg))]

mod art;
mod game;
#[cfg(rgb_inspect)]
mod inspection;

use game::{Cell, Room, DOOR, PLAYER_TILE};
use rgb_hal::{FrameIo, VideoAddress, VideoWrite};
use rgb_target::Dmg;

static ROOM_TILES: &[u8] = include_bytes!("../assets/tiles.bin");

fn put(address: u16, value: u8) -> VideoWrite {
    VideoWrite {
        address: VideoAddress::new(address).unwrap(),
        value,
    }
}

fn at((x, y): Cell, value: u8) -> VideoWrite {
    put(0x9800 + u16::from(y) * 32 + u16::from(x), value)
}

// Re-submit the remaining supported writes if a VBlank window closes mid-update.
fn display(port: &mut Dmg, mut writes: &[VideoWrite]) {
    loop {
        let count = port.end_frame(writes);
        if count == writes.len() {
            return;
        }
        writes = &writes[count..];
    }
}

fn draw_room(port: &mut Dmg, room: &Room) {
    display(port, &[put(0xff40, 0)]);
    for (i, byte) in ROOM_TILES
        .iter()
        .chain(art::OBJECTS.iter().flatten())
        .enumerate()
    {
        display(port, &[put(0x8000 + i as u16, *byte)]);
    }
    for y in 0..18 {
        for x in 0..20 {
            let cell = (x, y);
            let tile = if cell == room.player {
                PLAYER_TILE
            } else {
                room.ground(cell)
            };
            display(port, &[at(cell, tile)]);
        }
    }
    display(
        port,
        &[
            put(0xff42, 0),
            put(0xff43, 0),
            put(0xff47, 0xe4),
            put(0xff40, 0x91),
        ],
    );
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
    // This cartridge owns the LCD and joypad for its lifetime.
    let mut port = unsafe { Dmg::claim() };
    let mut room = Room::new();
    #[cfg(feature = "multicart")]
    {
        room.door_open = arcade.progress() == rgb_arcade::saves::Progress::Open;
    }
    draw_room(&mut port, &room);
    #[cfg(rgb_inspect)]
    let mut update = 0u16;
    #[cfg(all(rgb_inspect, not(rgb_inspect_named)))]
    let mut first_scanout = true;
    let mut previous = 0;
    loop {
        let pad = port.joypad();
        #[cfg(feature = "multicart")]
        let Some(pad) = arcade.shortcut.input(pad) else {
            return rgb_arcade::Exit::Menu;
        };
        #[cfg(feature = "multicart")]
        if room.door_open {
            arcade.store(rgb_arcade::saves::Progress::Open);
        }
        let old = room.player;
        #[cfg(feature = "multicart")]
        let capture = arcade.plate(rgb_arcade::Plate {
            active: true,
            x: old.0,
            y: old.1,
            on_switch: old == game::PLATE,
            door_open: room.door_open,
        });
        let was_open = room.door_open;
        #[cfg(all(rgb_inspect, not(rgb_inspect_named)))]
        let snapshot = inspection::capture(&room, update);
        room.move_player(pad & !previous);
        previous = pad;
        if old == room.player {
            display(&mut port, &[]);
        } else {
            let writes = [
                at(old, room.ground(old)),
                at(room.player, PLAYER_TILE),
                at(DOOR, room.ground(DOOR)),
            ];
            let count = if was_open == room.door_open { 2 } else { 3 };
            display(&mut port, &writes[..count]);
        }
        #[cfg(feature = "multicart")]
        capture.commit();
        #[cfg(rgb_inspect)]
        {
            // These VBlank writes affect the next scanout. The LCD frame just
            // completed belongs to the game state at the start of this update.
            #[cfg(rgb_inspect_named)]
            inspection::publish(update, old, was_open);
            #[cfg(not(rgb_inspect_named))]
            {
                // PyBoy still presents a blank picture on the first frame
                // after LCD enable. Wait for a full scanout before publishing.
                if !first_scanout {
                    inspection::publish(snapshot);
                }
                first_scanout = false;
            }
            update = update.wrapping_add(1);
        }
    }
});

#[cfg(not(feature = "multicart"))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        core::hint::spin_loop();
    }
}
