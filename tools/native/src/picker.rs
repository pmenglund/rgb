// SPDX-License-Identifier: MIT
use crate::common::*;
use anyhow::{bail, ensure, Context, Result};
use rustix::termios::*;
use std::{
    env, fs,
    io::{self, IsTerminal, Read, Write},
    path::{Path, PathBuf},
};

pub fn printable(path: &Path) -> Result<&str> {
    let s = path.to_str().context("invalid filename")?;
    ensure!(
        !s.chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')),
        "unsafe path"
    );
    Ok(s)
}
pub fn games(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut list = vec![];
    if dir.is_dir() {
        for e in fs::read_dir(dir)? {
            let e = e?;
            let p = e.path();
            if e.file_type()?.is_file() && rom(&p) && printable(&p).is_ok() {
                list.push(p)
            }
        }
    }
    list.sort_by_key(|p| p.to_string_lossy().to_lowercase());
    Ok(list)
}
fn rom(p: &Path) -> bool {
    p.extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("gb") || s.eq_ignore_ascii_case("gbc"))
}
pub fn interactive() -> bool {
    io::stdin().is_terminal() && io::stdout().is_terminal()
}
pub fn ask(prompt: &str) -> Result<String> {
    print!("{prompt} ");
    io::stdout().flush()?;
    let mut line = String::new();
    io::stdin().read_line(&mut line)?;
    Ok(line.trim().to_lowercase())
}
fn name(p: &Path) -> &str {
    p.file_name().unwrap().to_str().unwrap()
}
fn choose(folder: &Path) -> Result<PathBuf> {
    let list = games(folder)?;
    ensure!(!list.is_empty(), "no games in {}", folder.display());
    ensure!(
        interactive(),
        "a directory requires an interactive terminal. Supply a ROM file"
    );
    if env::var("TERM").is_ok_and(|s| !s.is_empty() && s != "dumb") {
        if let Ok(size) = tcgetwinsize(io::stdout()) {
            if size.ws_row >= 8 && size.ws_col >= 32 {
                return browse(
                    folder,
                    &list,
                    size.ws_row as usize - 6,
                    size.ws_col as usize - 2,
                );
            }
        }
    }
    println!("Choose a game in {}", folder.display());
    for (i, p) in list.iter().enumerate() {
        println!("{:3}  {}", i + 1, name(p))
    }
    loop {
        let a = ask("Game number (Enter to cancel)")?;
        if matches!(a.as_str(), "" | "q" | "quit") {
            bail!("cancelled. No device access")
        }
        if let Ok(i) = a.parse::<usize>() {
            if (1..=list.len()).contains(&i) {
                return Ok(list[i - 1].clone());
            }
        }
    }
}
fn browse(folder: &Path, list: &[PathBuf], page: usize, width: usize) -> Result<PathBuf> {
    struct Restore(Termios);
    impl Drop for Restore {
        fn drop(&mut self) {
            let _ = tcsetattr(io::stdin(), OptionalActions::Flush, &self.0);
            let _ = write!(io::stdout(), "\x1b[?1049l");
            let _ = io::stdout().flush();
        }
    }
    let guard = Restore(tcgetattr(io::stdin())?);
    let mut raw = guard.0.clone();
    raw.make_raw();
    tcsetattr(io::stdin(), OptionalActions::Flush, &raw)?;
    print!("\x1b[?1049h");
    let mut query = String::new();
    let mut index = 0usize;
    let line = |s: &str| {
        let mut n = 0;
        let text: String = s
            .chars()
            .take_while(|c| {
                n += unicode_width::UnicodeWidthChar::width(*c).unwrap_or(0);
                n <= width
            })
            .collect();
        print!(" {text}\r\n")
    };
    loop {
        let terms = query.to_lowercase();
        let matches = list
            .iter()
            .filter(|p| {
                terms
                    .split_whitespace()
                    .all(|s| name(p).to_lowercase().contains(s))
            })
            .collect::<Vec<_>>();
        let top = (index / page) * page;
        print!("\x1b[H\x1b[2J");
        line("RGB / Load game");
        line(printable(folder)?);
        line(&format!("Filter  {query}_"));
        line("Up/Down  Enter  Esc cancel  Ctrl-U clear");
        if matches.is_empty() {
            line("No matches")
        }
        for (i, p) in matches.iter().enumerate().skip(top).take(page) {
            line(&format!(
                "{} {}",
                if i == index { ">" } else { " " },
                name(p)
            ))
        }
        io::stdout().flush()?;
        let mut b = [0; 64];
        let n = io::stdin().read(&mut b)?;
        match &b[..n] {
            [] | [3 | 4 | 27] => bail!("cancelled. No device access"),
            [10 | 13] => {
                if let Some(p) = matches.get(index) {
                    return Ok((*p).clone());
                }
            }
            b"\x1b[A" | b"\x1bOA" => index = index.saturating_sub(1),
            b"\x1b[B" | b"\x1bOB" => index += 1,
            b"\x1b[5~" => index = index.saturating_sub(page),
            b"\x1b[6~" => index += page,
            b"\x1b[H" | b"\x1bOH" => index = 0,
            b"\x1b[F" | b"\x1bOF" => index = matches.len(),
            [8 | 127] => {
                query.pop();
                index = 0
            }
            [21] => {
                query.clear();
                index = 0
            }
            s => {
                if let Ok(text) = std::str::from_utf8(s) {
                    if !text.chars().any(char::is_control) && query.len() < 256 {
                        query.push_str(text);
                        index = 0
                    }
                }
            }
        }
        index = index.min(matches.len().saturating_sub(1))
    }
}
pub fn resolve(dir: &Path, game: Option<&Path>) -> Result<PathBuf> {
    let Some(p) = game else { return choose(dir) };
    let s = printable(p)?;
    if p.is_dir() {
        return choose(p);
    }
    if s.contains('/') || (rom(p) && exists(p)?) {
        return Ok(p.into());
    }
    let key = s.to_lowercase();
    let options: Vec<_> = games(dir)?
        .into_iter()
        .filter(|p| {
            name(p).to_lowercase() == key
                || p.file_stem().unwrap().to_string_lossy().to_lowercase() == key
        })
        .collect();
    ensure!(
        options.len() == 1,
        "no unique match for {s:?} in {}. Supply a full ROM path",
        dir.display()
    );
    Ok(options.into_iter().next().unwrap())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unique_only() -> Result<()> {
        let d = tempfile::tempdir()?;
        let p = d.path();
        fs::write(p.join("one.gb"), "")?;
        std::os::unix::fs::symlink(p.join("one.gb"), p.join("link.gb"))?;
        fs::write(p.join("bad\n.gb"), "")?;
        assert_eq!(games(p)?.len(), 1);
        assert_eq!(resolve(p, Some("ONE".as_ref()))?, p.join("one.gb"));
        fs::write(p.join("one.GBC"), "")?;
        assert!(resolve(p, Some("one".as_ref())).is_err());
        Ok(())
    }
}
