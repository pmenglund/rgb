// SPDX-License-Identifier: MIT
//! Studio endpoints use the same authenticated loopback server as the room editor.
use crate::{
    common::*,
    project,
    rooms::{load, nonce, DirectoryLock, FLAGS},
};
use anyhow::{ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use rustix::fs::{self, AtFlags, Mode, OFlags, CWD};
use serde_json::{json, Value};
use std::{fs::File, io::Write, os::fd::OwnedFd, path::Path};

fn dir(parent: impl std::os::fd::AsFd, name: &str) -> Result<OwnedFd> {
    Ok(fs::openat(
        parent,
        name,
        FLAGS | OFlags::DIRECTORY,
        Mode::empty(),
    )?)
}

fn available(folder: &OwnedFd, name: &str) -> Result<bool> {
    match fs::statat(folder, name, AtFlags::SYMLINK_NOFOLLOW) {
        Err(rustix::io::Errno::NOENT) => Ok(true),
        Ok(_) => Ok(false),
        Err(e) => Err(e.into()),
    }
}

// Publish the JSON last so incomplete images can never be replayed as a test.
pub(crate) fn write(
    folder: &OwnedFd,
    name: &str,
    data: &[u8],
    replace: Option<&[u8]>,
) -> Result<File> {
    let tmp = format!(".studio-{}", nonce()?);
    let mut f = File::from(fs::openat(
        folder,
        tmp.as_str(),
        OFlags::WRONLY | OFlags::NOFOLLOW | OFlags::EXCL | OFlags::CREATE | OFlags::CLOEXEC,
        Mode::from_raw_mode(0o600),
    )?);
    let result = (|| {
        f.write_all(data)?;
        f.sync_all()?;
        if let Some(before) = replace {
            ensure!(load(folder, name)? == before, "World changed before saving");
            fs::renameat(folder, tmp.as_str(), folder, name)?;
        } else {
            fs::renameat_with(
                folder,
                tmp.as_str(),
                folder,
                name,
                fs::RenameFlags::NOREPLACE,
            )?;
        }
        Ok(f)
    })();
    if result.is_err() {
        let _ = fs::unlinkat(folder, tmp.as_str(), AtFlags::empty());
    }
    result
}

pub fn world(body: Option<Value>) -> Result<Option<Value>> {
    let assets = dir(CWD, "assets")?;
    let _guard = body
        .as_ref()
        .map(|_| DirectoryLock::acquire(&assets))
        .transpose()?;
    let before = load(&assets, "studio.json")?;
    ensure!(
        parse(&before)?["version"] != 3 && body.as_ref().is_none_or(|b| b["world"]["version"] != 3),
        "Objects projects require an updated RGB Studio for Mac"
    );
    let revision = rgb_rom::digest(&before);
    let Some(edit) = body else {
        return Ok(Some(json!({"world":parse(&before)?,"revision":revision})));
    };
    ensure!(
        edit.as_object().is_some_and(|o| o.len() == 2) && edit["revision"].is_string(),
        "invalid edit"
    );
    if edit["revision"] != revision {
        return Ok(None);
    }
    let mut bytes = serde_json::to_vec_pretty(&edit["world"])?;
    bytes.push(b'\n');
    ensure!(bytes.len() <= 131072, "Studio file exceeds 128 KiB");
    rgb_rom::studio::compile(&bytes).map_err(|e| anyhow::anyhow!("{e}"))?;
    let old = parse(&before)?;
    let new = &edit["world"];
    ensure!(
        old["version"] == new["version"],
        "cannot change Studio schema in place"
    );
    if old["version"] == 2 {
        let next = old["next_id"].as_u64().context("missing next_id")?;
        let previous = old["rooms"].as_array().context("missing rooms")?;
        ensure!(
            new["next_id"].as_u64().unwrap() >= next
                && new["rooms"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|r| r["id"].as_u64().unwrap() >= next
                        || previous.iter().any(|p| p["id"] == r["id"])),
            "cannot reuse retired save IDs"
        );
    }
    write(&assets, "studio.json", &bytes, Some(&before))?;
    Ok(Some(json!({"revision":rgb_rom::digest(&bytes)})))
}

#[derive(Default)]
struct Recording {
    steps: Vec<Value>,
    shots: Vec<(String, Vec<u8>)>,
    frames: u64,
    saved: bool,
}
impl Recording {
    fn save(&self, name: &str) -> Result<bool> {
        let tests = dir(CWD, "tests")?;
        let _guard = DirectoryLock::acquire(&tests)?;
        let file = format!("{name}.json");
        if !available(&tests, &file)? {
            return Ok(false);
        }
        match fs::mkdirat(&tests, "golden", Mode::from_raw_mode(0o700)) {
            Ok(()) | Err(rustix::io::Errno::EXIST) => {}
            Err(e) => return Err(e.into()),
        }
        let golden = dir(&tests, "golden")?;
        for (key, _) in &self.shots {
            if !available(&golden, key)? {
                return Ok(false);
            }
        }
        let mut bytes = serde_json::to_vec_pretty(&self.steps)?;
        bytes.push(b'\n');
        publish(&tests, &golden, &self.shots, &file, &bytes)?;
        Ok(true)
    }
}

// Retain each open file until the scenario is durable. A failed later write
// must leave the name reusable, without removing somebody else's reference.
fn publish(
    tests: &OwnedFd,
    golden: &OwnedFd,
    shots: &[(String, Vec<u8>)],
    name: &str,
    json: &[u8],
) -> Result<()> {
    let mut created = Vec::with_capacity(shots.len() + 1);
    let result = (|| {
        for (key, image) in shots {
            created.push((golden, key.as_str(), write(golden, key, image, None)?));
        }
        fs::fsync(golden)?;
        created.push((tests, name, write(tests, name, json, None)?));
        fs::fsync(tests)?;
        Ok(())
    })();
    if result.is_err() {
        for (folder, key, file) in created.into_iter().rev() {
            if let (Ok(saved), Ok(now)) = (
                fs::fstat(&file),
                fs::statat(folder, key, AtFlags::SYMLINK_NOFOLLOW),
            ) {
                if saved.st_dev == now.st_dev && saved.st_ino == now.st_ino {
                    let _ = fs::unlinkat(folder, key, AtFlags::empty());
                }
            }
        }
        // Persist cleanup where possible without hiding the original I/O error.
        let _ = fs::fsync(tests);
        let _ = fs::fsync(golden);
    }
    result
}

pub struct Player {
    player: rgb_studio::Debugger,
    name: Option<String>,
    recording: Recording,
}
impl Player {
    pub fn new(name: Option<String>) -> Result<Self> {
        if let Some(n) = &name {
            ensure!(
                simple(n, 48),
                "Use a scenario name of 1..48 letters, digits, - or _"
            );
            ensure!(
                available(&dir(CWD, "tests")?, &format!("{n}.json"))?,
                "Choose a new test name"
            );
        }
        let rom = project::build(project::Mode::Inspect)?;
        let player =
            rgb_studio::Debugger::new(&rom, name.is_some()).map_err(|e| anyhow::anyhow!("{e}"))?;
        Ok(Self {
            player,
            name,
            recording: Recording::default(),
        })
    }

    pub fn send(&mut self, body: Option<Value>) -> Result<Option<Value>> {
        let mut q = body.unwrap_or(json!({}));
        let r = &mut self.recording;
        ensure!(q.is_object() && !r.saved, "Start a new session");
        let mark = matches!(q["action"].as_str(), Some("mark" | "save"));
        if mark {
            q["frames"] = 0.into();
        }
        for key in ["frames", "mask", "address"] {
            if q.get(key).is_none() {
                q[key] = 0.into();
            }
        }
        let count = q["frames"]
            .as_u64()
            .filter(|n| *n <= 120)
            .context("Invalid frame count")?;
        let mask = q["mask"]
            .as_u64()
            .filter(|n| *n <= 255)
            .context("Invalid buttons")?;
        let buttons: Vec<_> = ["right", "left", "up", "down", "a", "b", "select", "start"]
            .into_iter()
            .enumerate()
            .filter_map(|(i, b)| (mask & (1 << i) != 0).then_some(b))
            .collect();
        let extend = r.steps.last().is_some_and(|s| {
            s["buttons"] == json!(buttons)
                && s["expect"].is_null()
                && s["frames"].as_u64().unwrap_or_default() + count <= 3600
        });
        if self.name.is_some() && count > 0 {
            ensure!(
                r.frames + count <= 36000 && (extend || r.steps.len() < 1000),
                "Recording limit reached. Pause and save now."
            );
        }
        let (mut meta, image) = self
            .player
            .advance(&q)
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        if mark {
            let name = self.name.as_ref().context("Not recording")?;
            let step = r.steps.last_mut().context("Advance before saving")?;
            ensure!(meta["state"].is_object(), "Wait for published game state");
            if step["expect"].is_null() {
                ensure!(r.shots.len() < 64, "Up to 64 checkpoints");
                let key = format!("{name}-{}", r.frames);
                step["expect"] = meta["state"].take();
                step["expect_screenshot"] = json!(key);
                r.shots.push((format!("{key}.png"), image));
            }
            if q["action"] == "save" {
                if !r.save(name)? {
                    return Ok(None);
                }
                r.saved = true;
            }
            return Ok(Some(json!({"saved":r.saved,"checkpoints":r.shots.len()})));
        }
        if self.name.is_some() && count > 0 {
            r.frames += count;
            if extend {
                let step = r.steps.last_mut().context("Missing previous frame")?;
                step["frames"] =
                    (step["frames"].as_u64().context("Missing frame count")? + count).into();
            } else {
                r.steps.push(json!({"frames":count,"buttons":buttons}));
            }
        }
        meta["image"] = format!("data:image/png;base64,{}", STANDARD.encode(image)).into();
        meta["name"] = json!(self.name);
        Ok(Some(meta))
    }
}

pub fn report(rom: &Path, frames: u16, as_json: bool) -> Result<()> {
    let report = rgb_studio::stats(rom, frames).map_err(|e| anyhow::anyhow!("{e}"))?;
    display(&report, as_json)
}
pub fn display(report: &Value, as_json: bool) -> Result<()> {
    if as_json {
        println!("{report:#}");
        return Ok(());
    }
    let sample = &report["sample"];
    println!(
        "{} byte cartridge · {} {}",
        report["cartridge"],
        report["frames"],
        if let Some(name) = report["scenario"].as_str() {
            format!("ticks in {name} · {} without a picture", report["missed"])
        } else {
            "idle frames".into()
        }
    );
    for (label, values, key, max) in [
        ("Fixed ROM extent", report, "rom", "fixed_max"),
        ("Static WRAM", report, "static_wram", "wram_max"),
        ("Active sprites", sample, "sprites", "sprites_max"),
        ("Per scanline", sample, "line", "line_max"),
        ("Longest frame", sample, "longest", "normal"),
    ] {
        let used = values[key].as_u64().context("Missing measurement")?;
        let cap = values[max].as_u64().context("Missing budget")?;
        let fill = (20 * used + cap / 2)
            .checked_div(cap)
            .context("Invalid budget")?
            .min(20) as usize;
        println!(
            "{label:18} {}{} {used:>6} / {cap}{}",
            "█".repeat(fill),
            "·".repeat(20 - fill),
            if used > cap { " OVER" } else { "" }
        );
    }
    println!("Battery RAM {} bytes · frames over budget {} · lowest sampled SP {}\nStatic RAM excludes the stack. Frame samples include LCD-off time.",report["sram"],sample["stretched"],sample["sampled_min_sp"]);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retry_recording_after_last_file_fails() -> Result<()> {
        let root = tempfile::tempdir()?;
        let path = root.path();
        std::fs::create_dir(path.join("golden"))?;
        let tests = dir(CWD, path.to_str().unwrap())?;
        let golden = dir(&tests, "golden")?;
        let shots = vec![("a.png".into(), vec![1]), ("b.png".into(), vec![2])];
        std::fs::write(path.join("busy.json"), b"keep")?;
        assert!(publish(&tests, &golden, &shots, "busy.json", b"[]").is_err());
        assert_eq!(load(&tests, "busy.json")?, b"keep");
        assert_eq!(std::fs::read_dir(path.join("golden"))?.count(), 0);
        publish(&tests, &golden, &shots, "test.json", b"[]")?;
        assert_eq!(load(&golden, "a.png")?, vec![1]);
        assert_eq!(load(&golden, "b.png")?, vec![2]);
        Ok(())
    }
}
