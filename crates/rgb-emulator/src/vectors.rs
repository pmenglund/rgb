//! The external suite specifies flat RAM, without cartridge mapping or I/O.
use crate::{Machine, Registers, DMG_ENTRY};
use std::io::{BufRead, BufReader};

fn state(numbers: &mut impl Iterator<Item = u16>) -> (Registers, Vec<(u16, u8)>) {
    let mut next = || numbers.next().unwrap();
    let r = Registers {
        a: next() as u8,
        f: next() as u8,
        bc: next(),
        de: next(),
        hl: next(),
        sp: next(),
        pc: next(),
        ime: next() != 0,
    };
    (r, (0..next()).map(|_| (next(), next() as u8)).collect())
}

#[test]
#[ignore = "requires pinned SingleStepTests data via cargo xtask verify-pocket-cpu"]
fn single_step() {
    let file = std::fs::File::open(std::env::var_os("RGB_CPU_CASES").unwrap()).unwrap();
    let mut rom = vec![0; 32768];
    rom[0x14d] = 0xe7;
    let mut m = Machine::load(rom, DMG_ENTRY).unwrap();
    let mut ram = vec![0; 65536].into_boxed_slice();
    let mut count = 0;
    for line in BufReader::new(file).lines() {
        let line = line.unwrap();
        let (name, data) = line.split_once(' ').unwrap();
        let mut numbers = data.split_whitespace().map(|s| s.parse::<u16>().unwrap());
        let (regs, initial) = state(&mut numbers);
        let (expected, memory) = state(&mut numbers);
        let cycles = numbers.next().unwrap();
        m.reset();
        m.regs = regs;
        ram.fill(0);
        for (address, value) in initial {
            ram[address as usize] = value;
        }
        m.bus.flat_ram = Some(ram);
        m.step().unwrap();
        assert_eq!(m.regs, expected, "{name}");
        assert_eq!(m.bus.cycles, u64::from(cycles), "{name}");
        for (address, value) in memory {
            assert_eq!(m.bus.peek(address), value, "{name} {address:04x}");
        }
        // Idle cycles have no active pins. Check every transfer and its time,
        // including idle gaps before, between and after transfers.
        let mut transfers = m.bus.transfers.iter();
        for cycle in 1..=cycles / 4 {
            let direction = numbers.next().unwrap();
            if direction != 0 {
                let address = numbers.next().unwrap();
                let data = numbers.next().unwrap() as u8;
                assert_eq!(
                    transfers.next(),
                    Some(&(u64::from(cycle) * 4, direction, address, data)),
                    "{name}"
                );
            }
        }
        assert!(
            transfers.next().is_none() && numbers.next().is_none(),
            "{name}"
        );
        ram = m.bus.flat_ram.take().unwrap();
        count += 1;
    }
    assert_eq!(count, 498000);
    println!("{count} register, memory and T-cycle comparisons passed");
}
