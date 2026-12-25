#![no_std]
#![cfg_attr(all(rgb_inspect, not(rgb_inspect_named)), feature(used_with_arg))]

mod game;
#[cfg(rgb_inspect)]
mod inspection;

use game::{Cell, Room, PLAYER_TILE};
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
    for (i, byte) in ROOM_TILES.iter().enumerate() {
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

#[gb_rt::entry]
pub fn main() -> ! {
    // This cartridge owns the LCD and joypad for its lifetime.
    let mut port = unsafe { Dmg::claim() };
    let mut room = Room::new();
    draw_room(&mut port, &room);
    let mut previous = 0;
    #[cfg(rgb_inspect)]
    let mut update = 0u16;
    loop {
        let pad = port.joypad();
        let old = room.player;
        #[cfg(rgb_inspect)]
        let snapshot = inspection::capture(&room, update);
        room.step(pad, pad & !previous);
        previous = pad;
        if old == room.player {
            display(&mut port, &[]);
        } else {
            display(
                &mut port,
                &[at(old, room.ground(old)), at(room.player, PLAYER_TILE)],
            );
        }
        #[cfg(rgb_inspect)]
        {
            // Report the state that was on screen before these VBlank writes.
            if update != 0 {
                inspection::publish(snapshot);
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
