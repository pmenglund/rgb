// SPDX-License-Identifier: MIT
use crate::{common::*, picker, project, protocol::*, usb};
use anyhow::{bail, ensure, Context, Result};
use rgb_rom::digest;
use serde_json::json;
use std::{
    fs::{self, File},
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(clap::Subcommand)]
pub enum Action {
    /// List local games
    List,
    /// Preview a game, then confirm interactively before replacing the cartridge
    Load {
        game: Option<PathBuf>,
        #[arg(long)]
        dry_run: bool,
        #[arg(long, conflicts_with = "no_backup")]
        backup: Option<PathBuf>,
        #[arg(long)]
        no_backup: bool,
    },
    /// Interrupt playback and identify the Codex cartridge
    Probe,
    /// Compare two full reads and store a private backup
    Backup { directory: PathBuf },
    /// Compare an installed cartridge against a local ROM
    Verify { rom: PathBuf },
    /// Offline preview unless --apply SHA256 and --backup are supplied
    Flash {
        rom: PathBuf,
        #[arg(long, requires = "backup")]
        apply: Option<String>,
        #[arg(long)]
        backup: Option<PathBuf>,
    },
    /// Restore all 32 KiB, preview by default
    RestoreSave {
        save: PathBuf,
        #[arg(long)]
        rom: PathBuf,
        #[arg(long, requires = "backup")]
        apply: Option<String>,
        #[arg(long)]
        backup: Option<PathBuf>,
    },
}
fn game(path: &Path) -> Result<Vec<u8>> {
    let data = read(path, CAPACITY as u64)?;
    validate(&data)?;
    Ok(data)
}
pub(crate) fn project_rom() -> Result<(PathBuf, Option<String>)> {
    let v = project::version()?;
    let target = Path::new("target");
    ensure!(!target.is_symlink(), "symlinked target");
    if v == 1 {
        return Ok((target.join("cartridge.gb"), None));
    }
    let dir = target.join("cartridge");
    ensure!(!dir.is_symlink(), "symlinked cartridge directory");
    let info = json_file(dir.join("build.json"), 1024).context("run rgb build first")?;
    let file = info["file"].as_str().context("invalid build record")?;
    let slug = file
        .strip_suffix(".gb")
        .or_else(|| file.strip_suffix(".gbc"))
        .context("unexpected ROM extension")?;
    ensure!(
        slug.starts_with(|c: char| c.is_ascii_lowercase())
            && simple(slug, 64)
            && slug == slug.to_ascii_lowercase()
            && info["project_sha256"] == digest(&read("rgb.toml", 65536)?),
        "stale build record. Run rgb build"
    );
    Ok((
        dir.join(file),
        Some(
            info["rom_sha256"]
                .as_str()
                .context("invalid build record")?
                .into(),
        ),
    ))
}
fn save_data(p: &Path, rom: &[u8]) -> Result<Vec<u8>> {
    let data = read(p, SAVE as u64)?;
    ensure!(data.len() == SAVE, "save must contain exactly 32768 bytes");
    let manifest = p.with_file_name("backup.json");
    if exists(&manifest)? {
        let doc = json_file(manifest, 4096)?;
        ensure!(
            doc["save_sha256"] == digest(&data) && doc["rom_sha256"] == digest(rom),
            "save or ROM differs from backup record"
        );
    } else {
        eprintln!("Raw save has no backup manifest. Confirm its origin before writing.")
    }
    Ok(data)
}
fn store(dir: &Path, name: &str, data: &[u8]) -> Result<()> {
    let p = dir.join(name);
    let mut f = File::options()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&p)?;
    f.write_all(data)?;
    f.sync_all()?;
    ensure!(
        read(&p, data.len() as u64)? == data,
        "backup verification failed for {name}"
    );
    Ok(())
}
fn backup(cart: &mut dyn Device, dir: &Path) -> Result<(Vec<u8>, Vec<u8>)> {
    fs::DirBuilder::new().mode(0o700).create(dir)?;
    let rom = cart.rom(0, CAPACITY)?;
    let save = cart.save(None)?;
    ensure!(
        rom.len() == CAPACITY
            && save.len() == SAVE
            && cart.save(None)? == save
            && cart.rom(0, CAPACITY)? == rom,
        "incomplete or unstable backup"
    );
    store(dir, "physical.bin", &rom)?;
    store(dir, "save.sav", &save)?;
    let mut record = json!({"physical_sha256":digest(&rom),"save_sha256":digest(&save)});
    if rom[0x148] <= 7 {
        let game = &rom[..32768 << rom[0x148]];
        if validate(game).is_ok() {
            store(dir, "game.gbc", game)?;
            record["rom_sha256"] = digest(game).into();
        }
    }
    store(dir, "backup.json", &serde_json::to_vec_pretty(&record)?)?;
    File::open(dir)?.sync_all()?;
    File::open(dir.parent().unwrap())?.sync_all()?;
    Ok((rom, save))
}
enum Operation<'a> {
    Backup,
    Flash(&'a [u8]),
    Restore(&'a [u8], &'a [u8]),
}
fn perform(
    cart: &mut dyn Device,
    stop: &AtomicBool,
    op: Operation<'_>,
    dir: Option<&Path>,
) -> Result<()> {
    let header = cart.identify()?;
    let (mut expected, mut save) = if let Some(dir) = dir {
        let (r, s) = backup(cart, dir)?;
        ensure!(
            r[0x100..0x150] == header,
            "cartridge header changed during backup"
        );
        eprintln!("Verified backup at {}", dir.display());
        (r, s)
    } else {
        let Operation::Flash(rom) = op else {
            bail!("backup required")
        };
        let s = cart.save(None)?;
        ensure!(s.len() == SAVE, "incomplete save");
        let start = rom.len().next_multiple_of(SECTOR);
        let mut r = vec![255; start];
        if start < CAPACITY {
            r.extend(cart.rom(start, CAPACITY - start)?)
        }
        ensure!(r.len() == CAPACITY, "incomplete untouched sectors");
        (r, s)
    };
    match op {
        Operation::Backup => return Ok(()),
        Operation::Flash(rom) => {
            expected[..rom.len()].copy_from_slice(rom);
            expected[rom.len()..rom.len().next_multiple_of(SECTOR)].fill(255);
        }
        Operation::Restore(rom, _) => ensure!(
            expected.starts_with(rom),
            "save restore refused. Installed ROM differs from --rom"
        ),
    }
    ensure!(
        cart.identify()? == header && cart.save(None)? == save,
        "cartridge or save changed before write"
    );
    ensure!(!stop.load(Ordering::Relaxed), "cancelled before write");
    // Defer termination once a write begins. Always attempt complete verification
    // and let the outer session reset the FPGA before leaving the process.
    let result = (|| -> Result<()> {
        match op {
            Operation::Flash(rom) => cart.flash(rom)?,
            Operation::Restore(_, data) => {
                save = cart.save(Some(data))?;
                ensure!(save == data, "save failed readback")
            }
            Operation::Backup => unreachable!(),
        }
        ensure!(
            cart.identify()? == expected[0x100..0x150],
            "unexpected header after write"
        );
        ensure!(
            cart.rom(0, CAPACITY)? == expected && cart.save(None)? == save,
            "final ROM or save check failed"
        );
        Ok(())
    })();
    result.with_context(|| {
        format!(
            "Write incomplete or unverified. {}",
            dir.map_or_else(
                || "No backup was created.".into(),
                |d| format!("Retain {} for recovery.", d.display())
            )
        )
    })
}
fn fresh(dir: &Path) -> Result<()> {
    picker::printable(dir)?;
    ensure!(
        !exists(dir)? && dir.parent().is_some_and(Path::is_dir),
        "use a new backup directory inside an existing folder"
    );
    Ok(())
}
fn load(
    folder: &Path,
    input: Option<PathBuf>,
    dry: bool,
    backup: Option<PathBuf>,
    skip: bool,
) -> Result<()> {
    let (path, expected) = if input.is_none() && exists(Path::new(".rgb-project"))? {
        project_rom()?
    } else {
        (picker::resolve(folder, input.as_deref())?, None)
    };
    let p = std::path::absolute(path)?;
    picker::printable(&p)?;
    let rom = game(&p)?;
    let sha = digest(&rom);
    ensure!(
        expected.is_none_or(|s| s == sha),
        "cartridge changed since build"
    );
    let auto = backup.is_none();
    let dir = if skip {
        None
    } else {
        let dir = if let Some(d) = backup {
            std::path::absolute(d)?
        } else {
            home()?.join("RGB Backups").join(format!(
                "rgb-{}-{}",
                SystemTime::now().duration_since(UNIX_EPOCH)?.as_micros(),
                std::process::id()
            ))
        };
        picker::printable(&dir)?;
        ensure!(!exists(&dir)?, "backup already exists");
        if !auto {
            fresh(&dir)?
        }
        Some(dir)
    };
    println!(
        "Game     {} ({} KiB)\nHeader   {}, {} KiB RAM\nSHA-256  {sha}\nBackup   {}",
        p.display(),
        rom.len() / 1024,
        if rom[0x147] == 0 { "ROM only" } else { "MBC5" },
        match rom[0x149] {
            2 => 8,
            3 => 32,
            _ => 0,
        },
        dir.as_ref().map_or_else(
            || "Disabled for this load. No recovery copy will be made.".into(),
            |p| p.display().to_string()
        )
    );
    if dry {
        println!("Preview only. No device access.");
        return Ok(());
    }
    ensure!(
        picker::interactive(),
        "load requires an interactive terminal. Use --dry-run"
    );
    println!("This replaces the game on Player 01. The new game may overwrite the previous save.");
    let answer = picker::ask(if skip {
        "Load without backing up the current game and save? [y/N]"
    } else {
        "Back up the cartridge and load this game? [y/N]"
    })?;
    ensure!(
        matches!(answer.as_str(), "y" | "yes"),
        "cancelled. No device access"
    );
    let checked = game(&p)?;
    ensure!(digest(&checked) == sha, "game changed since preview");
    if let Some(dir) = &dir {
        if auto {
            private(dir.parent().unwrap())?
        }
        fresh(dir)?
    }
    usb::session(|cart, stop| perform(cart, stop, Operation::Flash(&checked), dir.as_deref()))?;
    println!(
        "Loaded and verified {}. {}",
        p.display(),
        if skip {
            "No backup was created."
        } else {
            "Keep your backup."
        }
    );
    Ok(())
}
fn write_preview(
    path: &Path,
    save: Option<&Path>,
    apply: Option<String>,
    backup: Option<PathBuf>,
) -> Result<()> {
    let rom = game(path)?;
    let save = save.map(|s| save_data(s, &rom)).transpose()?;
    let input = save.as_deref().unwrap_or(&rom);
    let sha = digest(input);
    let mut record = json!({"action":if save.is_some(){"restore-save"}else{"flash"},"rom_bytes":rom.len(),"rom_sha256":digest(&rom),"input_bytes":input.len(),"input_sha256":sha});
    let Some(approved) = apply else {
        record["mode"] = "offline preview".into();
        println!("{record:#}\nTo write, add --apply {sha} --backup <new-directory>");
        return Ok(());
    };
    ensure!(
        approved.eq_ignore_ascii_case(&sha),
        "--apply requires the full SHA-256 from the preview"
    );
    let dir = std::path::absolute(backup.context("--apply requires --backup")?)?;
    fresh(&dir)?;
    let op = if let Some(s) = save.as_ref() {
        Operation::Restore(&rom, s)
    } else {
        Operation::Flash(&rom)
    };
    usb::session(|cart, stop| perform(cart, stop, op, Some(&dir)))?;
    record["verified"] = true.into();
    record["backup"] = json!(dir);
    println!("{record:#}");
    Ok(())
}
pub fn execute(task: Action, root: &Path) -> Result<()> {
    let dir = if root.join("bundle.json").is_file() {
        crate::toolchain::override_path("RGB_GAMES_DIR").unwrap_or(home()?.join("RGB Games"))
    } else {
        root.join("games")
    };
    match task {
        Action::List => {
            let list = picker::games(&dir)?;
            if list.is_empty() {
                println!("No games in {}", dir.display())
            }
            for p in list {
                println!("{}", p.file_name().unwrap().to_string_lossy())
            }
        }
        Action::Load {
            game,
            dry_run,
            backup,
            no_backup,
        } => return load(&dir, game, dry_run, backup, no_backup),
        Action::Flash { rom, apply, backup } => return write_preview(&rom, None, apply, backup),
        Action::RestoreSave {
            save,
            rom,
            apply,
            backup,
        } => return write_preview(&rom, Some(&save), apply, backup),
        Action::Probe => {
            let h = usb::session(|c, _| c.identify())?;
            println!(
                "{}",
                json!({"action":"probe","chip":"ISSI IS29GL032","header_sha256":digest(&h),"mapper":h[0x47],"header_valid":h[0x34..0x4e].iter().fold(25u8,|a,&b|a.wrapping_add(b))==0})
            )
        }
        Action::Backup { directory } => {
            let p = std::path::absolute(directory)?;
            fresh(&p)?;
            usb::session(|c, s| perform(c, s, Operation::Backup, Some(&p)))?;
            println!("{}", json!({"action":"backup","backup":p}))
        }
        Action::Verify { rom } => {
            let data = game(&rom)?;
            usb::session(|c, _| {
                c.identify()?;
                ensure!(
                    c.rom(0, data.len())? == data,
                    "installed ROM differs from input"
                );
                Ok(())
            })?;
            println!(
                "{}",
                json!({"action":"verify","verified":true,"rom_sha256":digest(&data),"rom_bytes":data.len()})
            )
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Clone, Copy, PartialEq)]
    enum Fault {
        None,
        Short,
        SaveChange,
        HeaderChange,
        CorruptTail,
        CorruptSave,
        Interrupt,
    }
    struct Fake {
        physical: Vec<u8>,
        save: Vec<u8>,
        writes: usize,
        reads: usize,
        fault: Fault,
    }
    impl Fake {
        fn new(fault: Fault) -> Self {
            let mut physical = fixture(0, 0, 0);
            physical.resize(CAPACITY, 13);
            Self {
                physical,
                save: vec![7; SAVE],
                writes: 0,
                reads: 0,
                fault,
            }
        }
    }
    impl Device for Fake {
        fn identify(&mut self) -> Result<[u8; 80]> {
            let mut h: [u8; 80] = self.physical[0x100..0x150].try_into().unwrap();
            if self.reads > 0 && self.fault == Fault::HeaderChange {
                h[0] ^= 1
            }
            Ok(h)
        }
        fn rom(&mut self, start: usize, n: usize) -> Result<Vec<u8>> {
            Ok(self.physical[start..start + n - usize::from(self.fault == Fault::Short)].to_vec())
        }
        fn save(&mut self, replacement: Option<&[u8]>) -> Result<Vec<u8>> {
            if let Some(s) = replacement {
                self.writes += 1;
                self.save.copy_from_slice(s)
            }
            if self.reads == 1 && self.fault == Fault::SaveChange {
                self.save[0] ^= 1
            }
            self.reads += 1;
            Ok(self.save.clone())
        }
        fn flash(&mut self, image: &[u8]) -> Result<()> {
            self.writes += 1;
            self.physical[..SECTOR].fill(255);
            self.physical[..image.len()].copy_from_slice(image);
            match self.fault {
                Fault::CorruptTail => self.physical[CAPACITY - 1] ^= 1,
                Fault::CorruptSave => self.save[0] ^= 1,
                Fault::Interrupt => bail!("interrupted"),
                _ => {}
            }
            Ok(())
        }
    }
    #[test]
    fn verified_backup_and_restore() -> Result<()> {
        let d = tempfile::tempdir()?;
        let dir = d.path().join("original");
        let mut cart = Fake::new(Fault::None);
        let image = fixture(0, 0x1b, 2);
        let stop = AtomicBool::new(false);
        perform(&mut cart, &stop, Operation::Flash(&image), Some(&dir))?;
        assert_eq!(
            save_data(&dir.join("save.sav"), &fixture(0, 0, 0))?,
            vec![7; SAVE]
        );
        assert!(save_data(&dir.join("save.sav"), &image).is_err());
        assert!(cart.physical[image.len()..SECTOR].iter().all(|b| *b == 255));
        assert_eq!(cart.physical[SECTOR], 13);
        assert!(perform(
            &mut cart,
            &stop,
            Operation::Restore(&fixture(0, 0, 0), &[3; SAVE]),
            Some(&d.path().join("wrong"))
        )
        .is_err());
        assert_eq!(cart.writes, 1);
        perform(
            &mut cart,
            &stop,
            Operation::Restore(&image, &[3; SAVE]),
            Some(&d.path().join("restore")),
        )?;
        assert_eq!(cart.save, vec![3; SAVE]);
        Ok(())
    }
    #[test]
    fn abort_before_writes() -> Result<()> {
        let d = tempfile::tempdir()?;
        let image = fixture(0, 0, 0);
        for skip in [false, true] {
            for fault in [
                Fault::SaveChange,
                Fault::Short,
                Fault::HeaderChange,
                Fault::None,
            ] {
                let mut cart = Fake::new(fault);
                let tmp = tempfile::tempdir_in(d.path())?;
                let backup = tmp.path().join("bk");
                assert!(perform(
                    &mut cart,
                    &AtomicBool::new(fault == Fault::None),
                    Operation::Flash(&image),
                    (!skip).then_some(backup.as_path())
                )
                .is_err());
                assert_eq!(cart.writes, 0)
            }
        }
        Ok(())
    }
    #[test]
    fn collateral_damage_and_interruption() -> Result<()> {
        for skip in [false, true] {
            for fault in [Fault::CorruptTail, Fault::CorruptSave, Fault::Interrupt] {
                let mut cart = Fake::new(fault);
                let d = tempfile::tempdir()?;
                let dir = d.path().join("bk");
                let err = perform(
                    &mut cart,
                    &AtomicBool::new(false),
                    Operation::Flash(&fixture(0, 0, 0)),
                    (!skip).then_some(dir.as_path()),
                )
                .unwrap_err();
                assert_eq!(cart.writes, 1);
                assert_eq!(dir.join("backup.json").is_file(), !skip);
                assert!(err
                    .to_string()
                    .contains(if skip { "No backup" } else { "Retain" }));
            }
        }
        Ok(())
    }
    #[test]
    fn manifest_never_downgrades_to_raw() -> Result<()> {
        let d = tempfile::tempdir()?;
        let save = d.path().join("save.sav");
        fs::write(&save, [0; SAVE])?;
        let manifest = d.path().join("backup.json");
        std::os::unix::fs::symlink("absent", &manifest)?;
        assert!(save_data(&save, &[]).is_err());
        fs::remove_file(&manifest)?;
        fs::write(manifest, br#"{"save_sha256":"one","save_sha256":"two"}"#)?;
        assert!(save_data(&save, &[]).is_err());
        Ok(())
    }
}
