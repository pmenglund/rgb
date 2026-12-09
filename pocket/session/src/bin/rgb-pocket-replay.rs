//! Verify a replay against an explicitly selected cartridge, without a GUI.
use rgb_pocket_session::{local::read_regular, replay::Replay};
use std::{env, path::Path, process::ExitCode};

fn run() -> Result<(), String> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if !(2..=3).contains(&args.len()) {
        return Err("usage: rgb-pocket-replay DIRECTORY ROM [DESCRIPTOR]".into());
    }
    let dir = Path::new(&args[0]);
    let rom = read_regular(Path::new(&args[1]), 131072).map_err(|e| e.to_string())?;
    let descriptor = args
        .get(2)
        .map(|p| read_regular(Path::new(p), 65536))
        .transpose()
        .map_err(|e| e.to_string())?;
    let replay = Replay::load(dir).map_err(|_| "invalid replay file")?;
    let status = replay
        .play(rom, descriptor, 0, false, dir, |_| {})
        .map_err(|e| match e {
            rgb_pocket_session::replay::ReplayError::Diverged { frame, .. } => {
                format!("replay diverged at frame {frame}")
            }
            _ => "invalid replay, cartridge, build or checkpoint".into(),
        })?;
    println!("Headless verified replay through frame {}.", status.frame);
    Ok(())
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
