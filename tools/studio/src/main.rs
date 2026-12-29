//! JSON and PNG pipe for the standalone source installation.
// SPDX-License-Identifier: MIT
pub mod audio;
mod author;
mod library;
use std::{
    io::{self, BufRead, Write},
    path::Path,
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn debug(path: &Path, recording: bool) -> Result<()> {
    let mut player = rgb_studio::Debugger::new(path, recording)?;
    let mut output = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let (meta, image) = player.advance(&serde_json::from_str(&line?)?)?;
        writeln!(output, "{meta}")?;
        output.write_all(&image)?;
        output.flush()?;
    }
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [cmd] if cmd == "audio" => audio::run(),
        [cmd] if cmd == "author" => author::run(),
        [cmd, rom] if cmd == "debug" || cmd == "record" => debug(Path::new(rom), cmd == "record"),
        [cmd, rom, frames] if cmd == "stats" => {
            println!("{}", rgb_studio::stats(Path::new(rom), frames.parse()?)?);
            Ok(())
        }
        _ => Err("expected debug ROM, record ROM or stats ROM FRAMES".into()),
    }
}
