//! Measure the actual WRAM selector and doorway tile write at instruction
//! boundaries, independently of the Pocket inspection decoder.
use rgb_emulator::{Machine, CGB_ENTRY, FRAME_CYCLES};
use std::{env, fs};

fn main() {
    let mut args = env::args().skip(1);
    let mut machine = Machine::load(fs::read(args.next().unwrap()).unwrap(), CGB_ENTRY).unwrap();
    let base = args.next().unwrap().parse::<u16>().unwrap();
    assert!(machine.watch_wram(base, 59));
    let mut low = 0xe000;
    let mut previous = None;
    let mut opened = false;
    let mut shortest = u64::MAX;
    let mut commits = 0;
    // A canonical three-title cart, boot to row one, down, A, right, down.
    let sequence = [
        (0, 6),
        (8, 3),
        (0, 3),
        (16, 4),
        (0, 8),
        (1, 4),
        (0, 3),
        (8, 4),
        (0, 4),
    ];
    for (pad, count) in sequence {
        for _ in 0..count {
            let frame = machine.frames();
            let deadline = machine.cycles() + FRAME_CYCLES * 32;
            machine.set_buttons(pad);
            let mut tile = machine.peek(0x9909);
            let mut redraw = None;
            while machine.frames() == frame {
                assert!(machine.cycles() < deadline, "LCD stalled");
                low = low.min(machine.registers().sp);
                machine.step().unwrap();
                let next = machine.peek(0x9909);
                if tile == 8 && next == 9 {
                    redraw = Some(machine.cycles());
                }
                tile = next;
            }
            let writes = machine.take_writes();
            if frame == 0 {
                continue;
            }
            assert!(!writes.overflow);
            let mut it = writes.events.iter().filter(|w| w.address == base);
            let write = it.next().expect("missing selector");
            assert!(it.next().is_none());
            assert_eq!(write.mode, 1);
            assert_ne!(previous, Some(write.value));
            previous = Some(write.value);
            let remaining = machine.cycles() - write.cycle;
            assert!((1..=4560).contains(&remaining));
            shortest = shortest.min(remaining);
            commits += 1;
            if let Some(cycle) = redraw {
                assert!(!opened && cycle <= write.cycle);
                opened = true;
                println!(
                    "door_write_cycle={cycle} selector_cycle={} line={}",
                    write.cycle, write.line
                );
            }
        }
    }
    assert!(opened && low >= 0xca14);
    println!("commits={commits} minimum_remaining_cycles={shortest} lowest_sp={low}");
}
