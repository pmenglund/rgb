//! Button-only Pocket adapter for tools/test-multicart.py. All inspection is
//! read-only. Step at instruction boundaries to observe stack use during DMA.
use rgb_emulator::{Machine, Step, CGB_ENTRY, FRAME_CYCLES};
use std::io::{self, BufRead, Write};
use std::{env, fs};

fn main() -> io::Result<()> {
    let rom = fs::read(env::args_os().nth(1).expect("cartridge"))?;
    let mut machine = Machine::load(rom, CGB_ENTRY).unwrap();
    if let Some(path) = env::args_os().nth(2) {
        machine.import_save_ram(&fs::read(path)?).unwrap();
    }
    let mut output = io::stdout().lock();
    let mut low = 0xe000;
    let mut buf = [0i16; 8192];
    for command in io::stdin().lock().lines() {
        let cmd = command?;
        match cmd.as_str() {
            "reset" => {
                machine.reset();
                low = 0xe000;
            }
            "save" | "generation" => {
                let (generation, committed) = machine.committed_save().unwrap();
                assert_eq!(
                    machine.save_ram_enabled(),
                    Some(false),
                    "unfinished RAM transaction"
                );
                assert_eq!(
                    machine.save_ram().unwrap(),
                    &committed[..],
                    "unpublished RAM"
                );
                if cmd == "save" {
                    output.write_all(&committed[..])?;
                } else {
                    writeln!(output, "{generation}")?;
                }
            }
            "screen" => output.write_all(machine.pixels().unwrap())?,
            "map" => {
                for y in 0..18 {
                    output.write_all(machine.peek_slice(0x9800 + y * 32, 20).unwrap())?;
                }
            }
            _ => {
                let mask = cmd.parse::<u8>().unwrap();
                let frame = machine.frames();
                let deadline = machine.cycles() + FRAME_CYCLES * 32;
                machine.set_buttons(mask);
                while machine.frames() == frame {
                    let reg = machine.registers();
                    low = low.min(reg.sp);
                    assert!(reg.sp >= 0xca14, "stack overlap {reg:?}");
                    if machine.bank() != 1 {
                        assert!(reg.pc < 0x4000 && !reg.ime, "bank switch {reg:?}");
                    }
                    assert!(machine.cycles() < deadline, "LCD stalled {reg:?}");
                    assert_ne!(machine.step().unwrap(), Step::Stopped);
                }
                let n = machine.drain_audio(&mut buf);
                let peak = buf[..n].iter().map(|v| v.unsigned_abs()).max().unwrap_or(0);
                let r = machine.registers();
                writeln!(
                    output,
                    "{} {} {} {} {} {} {} {} {}",
                    machine.frames(),
                    machine.cycles(),
                    r.pc,
                    low,
                    machine.bank(),
                    machine.vblank_interrupts(),
                    peak,
                    machine.peek(0xff40),
                    machine.peek(0xc9ff)
                )?;
                output.write_all(machine.peek_slice(0xc900, 18).unwrap())?;
                for addr in [0xff12, 0xff1a, 0xff17, 0xff21] {
                    output.write_all(&[machine.peek(addr)])?;
                }
            }
        }
        output.flush()?;
    }
    Ok(())
}
