//! Verify a replay against an explicitly selected cartridge, without a GUI.
use rgb_pocket_session::{
    local::read_regular,
    replay::{Replay, ReplayError},
    save::read_copy,
};
use std::{env, path::Path, process::ExitCode};

fn run() -> Result<(), String> {
    let mut args: Vec<_> = env::args_os().skip(1).collect();
    let save = if args.len() >= 4 && args[args.len() - 2] == "--initial-save" {
        let path = args.pop().unwrap();
        args.pop();
        Some(path)
    } else {
        None
    };
    if !(2..=3).contains(&args.len()) {
        return Err(
            "usage: rgb-pocket-replay DIRECTORY ROM [DESCRIPTOR] [--initial-save FILE]".into(),
        );
    }
    let dir = Path::new(&args[0]);
    let rom = read_regular(Path::new(&args[1]), rgb_pocket_session::MAX_ROM_BYTES)
        .map_err(|e| e.to_string())?;
    let descriptor = args
        .get(2)
        .map(|p| read_regular(Path::new(p), 65536))
        .transpose()
        .map_err(|e| e.to_string())?;
    let replay = Replay::load(dir).map_err(|_| "invalid replay file")?;
    let result = if let Some(path) = save {
        let bytes = read_copy(Path::new(&path), &rgb_pocket_session::digest(&rom))
            .map_err(|_| "invalid or non-private initial save file")?;
        replay.play_with_save(rom, descriptor, 0, dir, &bytes, |_| {})
    } else {
        replay.play(rom, descriptor, 0, false, dir, |_| {})
    };
    let status = result.map_err(|e| match e {
        ReplayError::Diverged { frame, .. } => {
            let message = format!("replay diverged at frame {frame}");
            let root = env::var_os("RGB_POCKET_EVIDENCE")
                .unwrap_or_else(|| "target/rgb-pocket/evidence".into());
            let save = || -> std::io::Result<_> {
                let mut id = [0; 16];
                getrandom::fill(&mut id)
                    .map_err(|_| std::io::Error::other("random source unavailable"))?;
                let path = Path::new(&root)
                    .join(format!("divergence-{:032x}.json", u128::from_le_bytes(id)));
                std::fs::create_dir_all(&root)?;
                e.save_difference(&path)?;
                Ok(path)
            };
            match save() {
                Ok(path) => format!("{message}. Comparison saved to {}", path.display()),
                Err(error) => format!("{message}. Could not save comparison ({error})"),
            }
        }
        _ => "invalid replay, cartridge, build, checkpoint or initial save".into(),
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
