// SPDX-License-Identifier: MIT
use crate::{common::*, toolchain::*};
use anyhow::{ensure, Context, Result};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

pub fn slug(path: &Path) -> String {
    let s = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let mut name = s
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if name.is_empty() {
        name = "game".into()
    } else if name.as_bytes()[0].is_ascii_digit() {
        name.insert_str(0, "game-")
    }
    name.truncate(64);
    name.trim_end_matches('-').into()
}
pub fn version() -> Result<u8> {
    match read(".rgb-project", 64)
        .context("run inside a game created with rgb new")?
        .as_slice()
    {
        b"rgb-starter-v1\n" => Ok(1),
        b"rgb-starter-v2\n" => Ok(2),
        _ => anyhow::bail!("unrecognized .rgb-project"),
    }
}
pub enum Mode {
    Release,
    Inspect,
    Preview,
}
pub fn build(mode: Mode) -> Result<PathBuf> {
    let v = version()?;
    let l = lock();
    let p = json_file("reference/rust-target.json", 65536)?;
    ensure!(
        p["rust"]["commit"] == l.rust.commit
            && p["rust_gb"]["commit"] == l.rust_gb.commit
            && p["llvm"]["commit"] == l.llvm.commit
            && p["target"] == l.target,
        "project target differs from native CLI lock"
    );
    let t = Target::discover()?;
    t.check_llvm()?;
    if !t.sealed {
        eprintln!(
            "Legacy or external toolchain. Target libraries lack a native integrity receipt."
        );
    }
    let dir = env::current_dir()?.join("target/rgb-tools");
    ensure!(
        !Path::new("target").is_symlink() && !dir.is_symlink(),
        "symlinked build directory"
    );
    run(Command::new("cargo")
        .args([
            "build",
            "--quiet",
            "--locked",
            "--offline",
            "--manifest-path",
            "tools/rom/Cargo.toml",
            "--bin",
            "inspect",
            "--target-dir",
        ])
        .arg(&dir)
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env_remove("CARGO_BUILD_TARGET"))?;
    let inspect = || t.command(dir.join("debug/inspect"));
    let rom = if v == 1 {
        PathBuf::from("target/pressure-plate.gb")
    } else {
        PathBuf::from(probe(inspect().arg("--configure"), 30)?)
    };
    let mut c = t.command(&t.gb);
    c.args(["gb", "build"])
        .env_remove("CARGO_TARGET_DIR")
        .env("CARGO_NET_OFFLINE", "true");
    let color = rom.extension().is_some_and(|ext| ext == "gbc");
    if matches!(mode, Mode::Inspect) || color {
        let mut flags = env::var_os("RUSTFLAGS").unwrap_or_default();
        if matches!(mode, Mode::Inspect) {
            flags.push(" --cfg rgb_inspect");
        }
        if color {
            flags.push(" --cfg rgb_starter_gbc");
        }
        c.env("RUSTFLAGS", flags)
            .env_remove("CARGO_ENCODED_RUSTFLAGS");
    }
    c.stdout(std::fs::File::from(
        std::os::fd::AsFd::as_fd(&std::io::stderr()).try_clone_to_owned()?,
    ));
    run(&mut c)?;
    ensure!(rom.is_file(), "missing ROM {}", rom.display());
    match mode {
        Mode::Release => run(inspect().arg("--release").arg(&rom))?,
        Mode::Inspect => return Ok(fs::canonicalize(probe(inspect().arg(&rom), 30)?)?),
        Mode::Preview => {}
    }
    Ok(rom.canonicalize()?)
}
#[cfg(test)]
mod tests {
    #[test]
    fn names() {
        assert_eq!(super::slug("99 My Game".as_ref()), "game-99-my-game");
        assert_eq!(super::slug("!!!".as_ref()), "game")
    }
}
