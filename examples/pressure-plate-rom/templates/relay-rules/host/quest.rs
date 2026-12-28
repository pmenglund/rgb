//! Exercise the actual game, replacing only hardware I/O.
#[path = "../src/game.rs"]
mod game;

use game::{Room, World};
use rgb_game::{Button, Cell, Screen};
use rgb_hal::{FrameIo, GameIo, VideoWrite};
use std::cell::{Cell as Counter, RefCell};

#[derive(Default)]
struct Port {
    buttons: Counter<u8>,
    watch: Counter<u16>,
    tile: Counter<Option<u8>>,
    update: Counter<u16>,
    sounds: RefCell<Vec<(u16, u16, u8)>>,
    saves: RefCell<[[u8; 10]; 2]>,
}
impl FrameIo for &Port {
    fn joypad(&self) -> u8 {
        self.buttons.get()
    }
    fn end_frame(&mut self, writes: &[VideoWrite]) -> usize {
        for write in writes {
            if write.address.address() == self.watch.get() {
                self.tile.set(Some(write.value));
            }
        }
        writes.len()
    }
}
impl GameIo for &Port {
    fn pulse(&mut self, period: u16, envelope: u8) {
        self.sounds
            .borrow_mut()
            .push((self.update.get(), period, envelope));
    }
    fn read_slot(&mut self, second: bool) -> [u8; 10] {
        self.saves.borrow()[second as usize]
    }
    fn write_slot(&mut self, second: bool, data: &[u8; 10]) -> bool {
        self.saves.borrow_mut()[second as usize] = *data;
        true
    }
}

fn world() -> World {
    World {
        maps: *include_bytes!("../assets/cells.bin"),
        data: *include_bytes!("../assets/objects.bin"),
    }
}

fn run(world: &World, port: &Port, saved: [u8; 6], keys: &[u8]) -> (u8, u8, u8, Cell) {
    let mut screen = Screen::new(port, &[]);
    let (mut file, _) = screen.open_save(2);
    let mut game = Room::new(world);
    game.restore(saved);
    for &mask in keys {
        port.buttons.set(mask);
        screen.present();
        port.update.set(port.update.get() + 1);
        game.step(&mut screen, &mut file);
        game.draw(&mut screen);
    }
    (game.save_id(), game.power, game.page, game.player)
}

const A: u8 = Button::A as u8;
const B: u8 = Button::B as u8;
const SELECT: u8 = Button::Select as u8;
const GRANT: u16 = if cfg!(feature = "chime") { 1900 } else { 1790 };

#[test]
fn keeper_sound_follows_the_grant_and_never_repeats_on_hold() {
    let world = world();
    let port = Port::default();
    let denied = run(&world, &port, [8, 13, 9, 1, 1, 0], &[A]);
    assert_eq!((denied.0, denied.1), (8, 1));
    assert_ne!(denied.2, 0);
    let held = run(&world, &port, [8, 13, 9, 3, 3, 0], &[A, A, A]);
    assert_eq!(held, (8, 35, 14, Cell(13, 9)));
    let after = run(
        &world,
        &port,
        [8, 13, 9, 3, 3, 0],
        &[A, 0, A, 0, A, 0, A, 0, B, 0, SELECT],
    );
    assert_eq!(after, (8, 35, 0, Cell(13, 9)));
    let (_, saved) = Screen::new(&port, &[]).open_save(2);
    let saved = saved.unwrap();
    assert_eq!(saved, [8, 13, 9, 35, 3, 0]);
    // A restored lens is already held. Reset this deck and collect it anew.
    run(&world, &port, saved, &[A]);
    let reset = run(&world, &port, saved, &[B]);
    assert_eq!((reset.0, reset.1, reset.2), (8, 3, 0));
    run(&world, &port, [8, 13, 9, reset.1, 3, 0], &[A]);
    assert_eq!(
        *port.sounds.borrow(),
        [
            (1, 950, 0xa2),
            (2, GRANT, 0xa2),
            (5, GRANT, 0xa2),
            (11, 1790, 0xa2),
            (16, 1790, 0xa2),
            (18, GRANT, 0xa2)
        ]
    );
}

#[test]
fn moved_keeper_uses_stable_room_id() {
    let mut world = world();
    let port = Port::default();
    // Swap two complete records and maps. The stored room ID follows the record.
    for i in 0..82 {
        world.data.swap(3 + 8 * 82 + i, 3 + i);
    }
    for i in 0..360 {
        world.maps.swap(8 * 360 + i, i);
    }
    assert_eq!(
        run(&world, &port, [8, 13, 9, 3, 3, 0], &[A]),
        (8, 35, 14, Cell(13, 9))
    );
    // Same grant, same map, different permanent room ID.
    world.data[3 + 11] = 42;
    assert_eq!(
        run(&world, &port, [42, 13, 9, 3, 3, 0], &[A]),
        (42, 35, 14, Cell(13, 9))
    );
    assert_eq!(*port.sounds.borrow(), [(1, GRANT, 0xa2), (2, 1790, 0xa2)]);
}

#[test]
fn dock_tones_match_the_cartridge_contract() {
    let world = world();
    let port = Port::default();
    // The same lift denies entry, then opens. Holding A cannot retrigger it.
    let locked = run(&world, &port, [0, 17, 9, 0, 0, 0], &[A, A]);
    let open = run(&world, &port, [0, 17, 9, 3, 3, 0], &[A, A]);
    assert_eq!((locked.0, locked.2), (0, 5));
    assert_eq!((open.0, open.2), (1, 0));
    assert_eq!(*port.sounds.borrow(), [(1, 950, 0xa2), (3, 1790, 0xa2)]);
}

// Observe the last tile sent to the LCD, then press A on that same game instance.
// Do not ask the gate under test whether it thinks the door is open.
fn check_door(world: &World, room: u8, door: &[u8], power: u8, cleared: bool, port: &Port) -> bool {
    let (x, y, tile) = (door[1], door[2], door[3]);
    let target = world.data[3 + usize::from(door[6]) * 82 + 11];
    port.watch.set(0x9800 + u16::from(y) * 32 + u16::from(x));
    let mut screen = Screen::new(port, &[]);
    let (mut file, _) = screen.open_save(2);
    let mut game = Room::new(world);
    game.restore([room, x, y, power, power, 0]);
    assert_eq!((game.save_id(), game.player), (room, Cell(x, y)));
    game.draw(&mut screen);
    port.buttons.set(A);
    screen.present();
    let drawn = port.tile.get();
    let open = drawn == Some(tile + 1);
    port.update.set(1);
    game.step(&mut screen, &mut file);
    // Entry resets the clock even when the destination is this same room.
    let actual = (game.save_id(), game.clock(), game.hits);
    let expected = if open { (target, 0, 0) } else { (room, 1, 0) };
    if (!open && drawn != Some(tile)) || actual != expected {
        // A single numeric record lets the CLI locate this placement without
        // interpreting the Rust test runner's human-readable panic text.
        let tile_code = drawn.map_or(-1, i16::from);
        let (after, clock, hits) = actual;
        eprintln!("RGB_DOOR [{room},{x},{y},{power},{cleared},{tile_code},{after},{clock},{hits}]");
        panic!("room {room} door ({x}, {y}) to {target}, power {power}, cleared {cleared}, tile {drawn:?}, expected {expected:?}, got {actual:?}");
    }
    open
}

#[test]
fn every_door_draws_its_actual_entry_state() {
    visit_doors(|_, _, _, _, _| {});
}

fn visit_doors(mut observe: impl FnMut([u8; 3], u8, bool, bool, &Port)) {
    let mut world = world();
    let mut doors = 0;
    for i in 0..usize::from(world.data[0]) {
        let record = 3 + i * 82;
        let room = world.data[record + 11];
        for slot in 0..8 {
            let start = record + 2 + slot * 10;
            if world.data[start] != 1 {
                continue;
            }
            doors += 1;
            let masks = [world.data[start + 4], world.data[start + 5]];
            // Neutral masks expose custom gates hidden by the original world.
            for (cleared, values) in [(false, masks), (true, [0, 0])] {
                world.data[start + 4..start + 6].copy_from_slice(&values);
                for power in 0..=u8::MAX {
                    let door = &world.data[start..start + 10];
                    let port = Port::default();
                    let open = check_door(&world, room, door, power, cleared, &port);
                    observe([room, door[1], door[2]], power, cleared, open, &port);
                }
            }
            world.data[start + 4..start + 6].copy_from_slice(&masks);
        }
    }
    assert!(doors > 0);
    println!("RGB_DOORS {doors}");
}

#[cfg(feature = "dock")]
#[test]
fn dock_gate_follows_both_room_ids() {
    let mut world = world();
    let door = 3 + 2 + 4 * 10;
    assert_eq!(&world.data[door..door + 7], &[1, 17, 9, 8, 3, 252, 1]);
    world.data[door + 4..door + 6].fill(0);
    // Change only the permanent IDs. Runtime indices and gate masks stay identical.
    for (from, to) in [(0, 1), (42, 1), (0, 43)] {
        world.data[3 + 11] = from;
        world.data[3 + 82 + 11] = to;
        for power in 0..=u8::MAX {
            let open = check_door(
                &world,
                from,
                &world.data[door..door + 10],
                power,
                true,
                &Port::default(),
            );
            assert_eq!(
                open,
                (from, to) != (0, 1) || power & 9 == 1,
                "{from} to {to}, power {power}"
            );
        }
    }
}
