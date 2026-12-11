//! Bounded compatibility probe. Accept ROM bytes on stdin so private paths
//! never enter the emulator's command line or diagnostic output.
use rgb_pocket_session::{Request, Session};
use serde::Deserialize;
use serde_json::json;
use std::io::{self, BufRead, Read, Write};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Probe {
    rom_bytes: usize,
    addresses: Vec<u16>,
    descriptor: Option<serde_json::Value>,
}

fn main() -> Result<(), String> {
    let mut input = io::stdin().lock();
    let mut out = io::stdout().lock();
    let mut line = String::new();
    input
        .by_ref()
        .take(65536)
        .read_line(&mut line)
        .map_err(|e| e.to_string())?;
    let probe: Probe = serde_json::from_str(&line).map_err(|_| "invalid probe")?;
    if probe.rom_bytes > rgb_pocket_session::MAX_ROM_BYTES || probe.addresses.len() > 32 {
        return Err("probe outside bounds".into());
    }
    let mut rom = vec![0; probe.rom_bytes];
    input.read_exact(&mut rom).map_err(|e| e.to_string())?;
    let descriptor = probe.descriptor.map(|v| serde_json::to_vec(&v).unwrap());
    let session = Session::open(rom, descriptor, 0).map_err(|e| format!("{e:?}"))?;
    let client = session.connect(true).map_err(|e| format!("{e:?}"))?;
    let id = client.status().map_err(|e| format!("{e:?}"))?.identity;
    for (i, button) in input.bytes().take(3600).enumerate() {
        let button = button.map_err(|e| e.to_string())?;
        client
            .set_buttons(Request::new(&id, format!("b{i}")), button)
            .map_err(|e| format!("{e:?}"))?;
        let cap = client
            .step(Request::new(&id, format!("s{i}")))
            .map_err(|e| format!("{e:?}"))?;
        let s = &cap.snapshot;
        let values = probe
            .addresses
            .iter()
            .map(|&a| s.read(a, 1).map(|b| b[0]))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| "unavailable probe address")?;
        let record = json!({
            "frame":s.frame, "cycle":s.cycle, "pc":s.cpu.pc,
            "registers":[s.cpu.bc,s.cpu.de,s.cpu.hl], "bytes":values,
            "rgb":s.rgb_sha256, "game":s.game, "vblank_irq":s.interrupts,
            "engine":id.profile.engine_revision, "startup":id.profile.startup_profile
        });
        client.release(&cap.id).map_err(|e| format!("{e:?}"))?;
        writeln!(out, "{record}")
            .and_then(|_| out.flush())
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
