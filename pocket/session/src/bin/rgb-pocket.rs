//! Headless frame stream. Each decimal button mask advances one picture.
use rgb_emulator::{DMG_ENTRY, FRAME_CYCLES, Machine};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::File,
    io::{self, BufRead, Read, Write},
    process::ExitCode,
};

fn run() -> Result<(), String> {
    let path = env::args_os().nth(1).ok_or("usage: rgb-pocket ROM.gb")?;
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|f| f.take(131073).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    let digest: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let mut machine = Machine::load(bytes, DMG_ENTRY).map_err(|e| e.to_string())?;
    let mut out = io::BufWriter::new(io::stdout().lock());
    let mut line = String::new();
    let mut input = io::stdin().lock();
    loop {
        line.clear();
        if input
            .by_ref()
            .take(16)
            .read_line(&mut line)
            .map_err(|e| e.to_string())?
            == 0
        {
            return Ok(());
        }
        if line.len() >= 16 {
            return Err("expected one decimal button mask".into());
        }
        let mask = line
            .trim()
            .parse::<u8>()
            .map_err(|_| "expected a mask from 0 to 255")?;
        let before = machine.vblank_interrupts();
        machine
            .advance(mask, FRAME_CYCLES * 360, || false)
            .map_err(|e| {
                format!(
                    "advance failed at PC {:#06x}: {e:?}",
                    machine.registers().pc
                )
            })?;
        let header = json!({"frame":machine.frames(),"cycle":machine.cycles(),"pc":machine.registers().pc,
            "rom_sha256":digest,"buttons":machine.buttons(),"lcdc":machine.peek(0xff40),
            "vblank_interrupts":machine.vblank_interrupts()-before,"irq_line":machine.last_vblank_interrupt_line()});
        let map: [u8; 360] =
            std::array::from_fn(|i| machine.peek(0x9800 + (i / 20 * 32 + i % 20) as u16));
        writeln!(out, "{header}")
            .and_then(|_| out.write_all(&map))
            .and_then(|_| out.write_all(machine.pixels().unwrap()))
            .and_then(|_| out.flush())
            .map_err(|e| e.to_string())?;
    }
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
