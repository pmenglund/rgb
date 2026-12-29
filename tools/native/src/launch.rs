// SPDX-License-Identifier: MIT
use crate::{
    common::*,
    project::{self, Mode},
    scenario, toolchain,
};
use anyhow::{ensure, Context, Result};
use signal_hook::{
    consts::{SIGINT, SIGTERM},
    flag,
};
use std::{
    collections::BTreeMap,
    env, fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process::{Child, Command},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread::sleep,
    time::{Duration, SystemTime},
};
use wait_timeout::ChildExt;

pub fn entry(dest: &Path) -> Result<()> {
    let play = dest.join("play");
    fs::rename(&play, dest.join("play-legacy"))?;
    // Keep generated games relocatable and free of personal paths.
    let mut f = tempfile::NamedTempFile::new_in(dest)?;
    use std::{io::Write, os::unix::fs::PermissionsExt};
    f.write_all(
        br#"#!/bin/sh
set -eu
if [ -n "${RGB_CLI:-}" ]; then
    exec "$RGB_CLI" launch "$0" "$@"
elif [ -x "$HOME/.local/bin/rgb" ]; then
    exec "$HOME/.local/bin/rgb" launch "$0" "$@"
elif command -v rgb >/dev/null 2>&1; then
    exec rgb launch "$0" "$@"
fi
echo 'Install RGB with tools/rgb install or set RGB_CLI to the native command.' >&2
exit 127
"#,
    )?;
    f.as_file()
        .set_permissions(fs::Permissions::from_mode(0o755))?;
    f.persist_noclobber(play)?;
    Ok(())
}
#[derive(clap::Args)]
pub struct Launch {
    script: PathBuf,
    #[arg(long,conflicts_with_all=["test","inspect","pyboy","preview"])]
    build_only: bool,
    #[arg(long,conflicts_with_all=["test","inspect","pyboy"])]
    preview: bool,
    #[arg(long, conflicts_with = "inspect")]
    test: bool,
    #[arg(long)]
    inspect: bool,
    #[arg(long)]
    pyboy: bool,
    #[arg(long, requires = "test", conflicts_with = "pyboy")]
    compare: bool,
    /// Check door consistency and tests/rules/expectations.json
    #[arg(long, requires = "test", conflicts_with_all = ["pyboy", "compare", "scripts"])]
    rules: bool,
    #[arg(long, requires = "rules")]
    json: bool,
    #[arg(requires = "test")]
    scripts: Vec<PathBuf>,
}
impl Launch {
    pub fn run(self) -> Result<bool> {
        let path = self.script.canonicalize()?;
        env::set_current_dir(path.parent().context("missing game directory")?)?;
        if self.build_only {
            project::build(Mode::Release)?;
        } else if self.preview {
            println!("{}", project::build(Mode::Preview)?.display());
        } else if self.rules {
            return crate::rules::check(self.json);
        } else if self.test {
            scenario::test(self.scripts, self.pyboy, self.compare)?
        } else {
            play(self.inspect, self.pyboy)?
        }
        Ok(true)
    }
}
// Tests always use the Rust core unless the caller explicitly asks for PyBoy.
pub fn use_pyboy(explicit: bool) -> Result<bool> {
    if explicit || !cfg!(target_os = "linux") {
        return Ok(explicit);
    }
    match env::var("RGB_LINUX_PLAYER").as_deref() {
        Ok("sdl") => Ok(false),
        Ok("pyboy") | Err(env::VarError::NotPresent) => Ok(true),
        _ => anyhow::bail!("RGB_LINUX_PLAYER must be pyboy or sdl"),
    }
}
fn command(path: &Path, pyboy: bool, watch: bool) -> Result<Command> {
    if use_pyboy(pyboy)? {
        let mut c = Command::new(toolchain::python()?);
        c.args(["-B", "tools/rgb_screen.py"]).arg(path);
        Ok(c)
    } else if cfg!(target_os = "macos") {
        let app = toolchain::app()?;
        let mut c = if watch {
            Command::new(app.join("Contents/MacOS/RGBPocket"))
        } else {
            let mut c = Command::new("open");
            c.arg("-n").arg(app).arg("--args");
            c
        };
        c.arg("--rom").arg(path);
        Ok(c)
    } else {
        let mut c = Command::new(env::current_exe()?);
        c.arg("player").arg(path);
        Ok(c)
    }
}
pub fn play(inspect: bool, pyboy: bool) -> Result<()> {
    let path = project::build(if inspect {
        Mode::Inspect
    } else {
        Mode::Preview
    })?;
    run(&mut command(&path, pyboy, false)?)
}
type Inputs = BTreeMap<PathBuf, (SystemTime, u64, u64)>;
fn scan(root: &Path, p: &Path, files: &mut Inputs) -> Result<()> {
    if matches!(
        p.to_str(),
        Some("assets/tiles.bin" | "assets/cells.bin" | "assets/objects.bin" | "assets/audio.bin")
    ) || p.file_name().is_some_and(|s| s == "target")
    {
        return Ok(());
    }
    let path = root.join(p);
    let m = match path.symlink_metadata() {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    if m.is_dir() {
        for e in fs::read_dir(path)? {
            scan(root, &p.join(e?.file_name()), files)?
        }
    } else if m.is_file() {
        files.insert(p.into(), (m.modified()?, m.len(), m.ino()));
    }
    Ok(())
}
fn snapshot(root: &Path) -> Result<Inputs> {
    let mut files = Inputs::new();
    for p in [
        "rgb.toml",
        "Cargo.toml",
        "header.toml",
        "build.rs",
        "assets",
        "src",
        "crates",
    ] {
        scan(root, p.as_ref(), &mut files)?
    }
    Ok(files)
}
struct Player(Child);
impl Drop for Player {
    fn drop(&mut self) {
        use rustix::process::{kill_process, Pid, Signal};
        if let Ok(None) = self.0.try_wait() {
            if let Some(id) = Pid::from_raw(self.0.id() as i32) {
                let _ = kill_process(id, Signal::TERM);
            }
            if !matches!(self.0.wait_timeout(Duration::from_secs(3)), Ok(Some(_))) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }
    }
}
pub fn interrupted() -> Result<Arc<AtomicBool>> {
    let stop = Arc::new(AtomicBool::new(false));
    for sig in [SIGINT, SIGTERM] {
        flag::register(sig, stop.clone())?;
    }
    Ok(stop)
}
pub fn watch(pyboy: bool) -> Result<()> {
    project::version()?;
    let stop = interrupted()?;
    let mut player: Option<Player> = None;
    let mut last = None;
    let root = Path::new(".");
    println!("Watching game files. Press Ctrl-C to stop.");
    while !stop.load(Ordering::Relaxed) {
        let current = snapshot(root)?;
        if last.as_ref() != Some(&current) {
            sleep(Duration::from_millis(200));
            if snapshot(root)? != current {
                continue;
            }
            last = Some(current);
            println!("Building preview…");
            match project::build(Mode::Preview) {
                Err(e) => eprintln!("Build failed: {e:#}. Save a change to retry."),
                Ok(rom) => {
                    ensure!(rom.is_file(), "missing preview ROM");
                    let mut cmd = command(&rom, pyboy, true)?;
                    drop(player.take());
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    player = Some(Player(cmd.spawn()?));
                    println!("Started {}", rom.display());
                }
            }
        }
        if let Some(p) = &mut player {
            if let Some(status) = p.0.try_wait()? {
                println!("Player exited ({status}). Save to restart.");
                player = None
            }
        }
        sleep(Duration::from_millis(250));
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn watch_inputs() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let d = dir.path();
        fs::create_dir_all(d.join("assets/rooms"))?;
        let p = d.join("assets/rooms/hall.json");
        fs::write(&p, "a")?;
        let old = snapshot(d)?;
        fs::write(d.join("assets/tiles.bin"), "b")?;
        assert_eq!(snapshot(d)?, old);
        fs::write(d.join("swap"), "b")?;
        fs::rename(d.join("swap"), &p)?;
        assert_ne!(snapshot(d)?, old);
        Ok(())
    }
}
