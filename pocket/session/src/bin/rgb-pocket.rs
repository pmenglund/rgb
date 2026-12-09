//! Headless frame stream. Each decimal button mask advances one picture.
use rgb_pocket_session::{Request, Session};
use serde_json::json;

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
    let session = Session::open(bytes, None, 0).map_err(|e| format!("{e:?}"))?;
    let client = session.connect(true).map_err(|e| format!("{e:?}"))?;
    let identity = client.status().map_err(|e| format!("{e:?}"))?.identity;
    let mut index = 0u64;
    let mut before = 0;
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
        index += 1;
        client
            .set_buttons(Request::new(&identity, format!("buttons-{index}")), mask)
            .map_err(|e| format!("{e:?}"))?;
        let capture = client
            .step(Request::new(&identity, format!("step-{index}")))
            .map_err(|e| format!("{e:?}"))?;
        let s = &capture.snapshot;
        let header = json!({"frame":s.frame,"cycle":s.cycle,"pc":s.cpu.pc,
            "rom_sha256":identity.profile.rom_sha256,"buttons":s.cpu.buttons,"lcdc":s.read(0xff40,1).unwrap()[0],
            "vblank_interrupts":s.interrupts-before,"irq_line":s.irq_line});
        before = s.interrupts;
        let mut map = Vec::with_capacity(360);
        for y in 0..18 {
            map.extend(s.read(0x9800 + y * 32, 20).unwrap());
        }
        client.release(&capture.id).map_err(|e| format!("{e:?}"))?;
        writeln!(out, "{header}")
            .and_then(|_| out.write_all(&map))
            .and_then(|_| out.write_all(&s.pixels))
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
