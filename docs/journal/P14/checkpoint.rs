// SPDX-License-Identifier: MIT
//! Power-cycle the production cartridge at a committed checkpoint in Pocket's core.
use rgb_emulator::{Machine, DMG_ENTRY};

fn play(machine: &mut Machine, buttons: u8, frames: u32) -> u16 {
    let mut peak = 0;
    let mut buffer = [0; 8192];
    for _ in 0..frames {
        machine.advance(buttons, 4_194_304, || false).unwrap();
        let n = machine.drain_audio(&mut buffer);
        for pair in buffer[..n].chunks_exact(2) {
            assert_eq!(pair[0], pair[1]);
            peak = peak.max(pair[0].unsigned_abs());
        }
    }
    peak
}

fn main() {
    let rom = std::fs::read(std::env::args_os().nth(1).unwrap()).unwrap();
    let mut game = Machine::load(rom.clone(), DMG_ENTRY).unwrap();
    play(&mut game, 0, 2);
    assert_eq!(play(&mut game, 1, 96), 0);
    let pickup = play(&mut game, 2, 382);
    assert!(pickup > 0);
    play(&mut game, 0, 4);
    assert_eq!(game.peek(0x9831), 11);
    let player = game.peek(0xfe01);
    let save = play(&mut game, 64, 6);
    assert!(save > 0);
    let (generation, image) = game.committed_save().unwrap();
    assert_eq!(generation, 1);
    let mut resumed = Machine::load(rom, DMG_ENTRY).unwrap();
    resumed.import_save_ram(&image[..]).unwrap();
    play(&mut resumed, 0, 4);
    assert_eq!(resumed.peek(0xfe01), player);
    assert_eq!(resumed.peek(0x9831), 11);
    println!(
        r#"{{"pickup_peak":{pickup},"save_peak":{save},"generation":{generation},"oam_x":{player},"inventory_tile":11}}"#
    );
}
