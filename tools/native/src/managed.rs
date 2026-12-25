// SPDX-License-Identifier: MIT
use crate::common::*;
use anyhow::{ensure, Context, Result};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;
pub fn base() -> Result<PathBuf> {
    Ok(home()?.join(".local/share/rgb/sm83"))
}

const PATTERNS: &[&str] = &[
    "rust-z80/build/*/stage1/bin/rustc",
    "rust-z80/build/*/stage1/lib/librustc_driver-*",
    "rust-z80/build/*/stage1/rgb-toolchain.json",
    "rust-z80/build/*/llvm/bin/llvm-nm",
    "rust-z80/build/*/llvm/bin/llvm-size",
    "rust-z80/build/*/llvm/bin/llvm-objdump",
    "packager/bin/cargo-gb",
    "packager/.crates2.json",
    "RGBPocket.app/Contents/MacOS/RGBPocket",
    "emulator/bin/python",
    "emulator/bin/python3",
    "emulator/lib/python*/site-packages/pyboy/__init__.py",
    "emulator/lib/python*/site-packages/numpy/__init__.py",
    "emulator/lib/python*/site-packages/sdl2/__init__.py",
];

pub fn pocket(base: &Path, config: &Path, record: bool) -> Result<()> {
    let app = base.join("RGBPocket-v2.app");
    let bin = app.join("Contents/MacOS/RGBPocket");
    let receipt = config.join("pocket-v2.sha256");
    if exists(&receipt)? {
        owned(&receipt, false)?;
        ensure!(
            fs::read_to_string(receipt)?.trim() == hash(&bin)?,
            "Managed RGB Pocket v2 changed"
        )
    } else if record {
        private(config)?;
        let mut f = NamedTempFile::new_in(config)?;
        writeln!(f, "{}", hash(&bin)?)?;
        f.persist_noclobber(receipt)?;
    } else {
        ensure!(!exists(&app)?, "Missing RGB Pocket v2 record")
    }
    Ok(())
}
pub fn check(record: bool) -> Result<()> {
    verify(&base()?, &home()?.join(".config/rgb"), record)
}
fn verify(base: &Path, config: &Path, record: bool) -> Result<()> {
    for dir in [
        base.parent().unwrap(),
        base,
        config,
        &base.join("rust-z80"),
        &base.join("packager"),
        &base.join("emulator"),
        &base.join("RGBPocket.app"),
        &base.join("RGBPocket-v2.app"),
    ] {
        if exists(dir)? {
            owned(dir, true)?
        }
    }
    pocket(base, config, false)?;
    let receipt = config.join("sm83.json");
    let expected: BTreeMap<String, String> = if exists(&receipt)? {
        owned(&receipt, false)?;
        let v = json_file(&receipt, 1048576)?;
        ensure!(
            v.as_object().is_some_and(|o| !o.is_empty()),
            "invalid tool receipt"
        );
        serde_json::from_value(v)?
    } else if !record {
        return Ok(());
    } else {
        BTreeMap::new()
    };
    let mut actual = BTreeMap::new();
    let prefix = glob::Pattern::escape(base.to_str().context("invalid tool directory")?);
    for pattern in PATTERNS {
        for entry in glob::glob(&format!("{prefix}/{pattern}"))? {
            let p = entry?;
            if p.is_file() {
                actual.insert(
                    p.strip_prefix(base)?
                        .to_str()
                        .context("invalid tool path")?
                        .to_owned(),
                    hash(&p)?,
                );
            }
        }
    }
    for (k, v) in &expected {
        ensure!(
            actual.get(k) == Some(v),
            "Managed tool changed or disappeared: {k}"
        )
    }
    if record && actual != expected {
        private(config)?;
        let mut f = NamedTempFile::new_in(config)?;
        writeln!(f, "{}", serde_json::to_string_pretty(&actual)?)?;
        f.persist(receipt)?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tamper() {
        let d = tempfile::tempdir().unwrap();
        let b = d.path().join("rgb/sm83");
        let c = d.path().join("config");
        private(&b.join("packager/bin")).unwrap();
        let p = b.join("packager/bin/cargo-gb");
        fs::write(&p, "a").unwrap();
        verify(&b, &c, true).unwrap();
        fs::write(&p, "b").unwrap();
        assert!(verify(&b, &c, false).is_err());
        assert!(verify(&b, &c, true).is_err())
    }
}

// sm83.json must retain the legacy key set. Bind the entire managed sysroot
// separately, including target rlibs and host-side linker executables.
pub fn inventory(stage: &Path) -> Result<String> {
    fn visit(root: &Path, p: &Path, files: &mut BTreeMap<String, String>) -> Result<()> {
        let m = p.symlink_metadata()?;
        if m.is_dir() {
            for e in fs::read_dir(p)? {
                visit(root, &e?.path(), files)?
            }
        } else {
            ensure!(
                m.is_file() || m.is_symlink() && p.is_file(),
                "unexpected compiler entry {}",
                p.display()
            );
            let name = p
                .strip_prefix(root)?
                .to_str()
                .context("non-UTF8 compiler entry")?;
            files.insert(name.into(), hash(p)?);
        }
        Ok(())
    }
    let mut files = BTreeMap::new();
    let build = stage.parent().context("missing compiler directory")?;
    visit(build, stage, &mut files)?;
    for tool in ["llvm-nm", "llvm-size", "llvm-objdump"] {
        let p = build.join("llvm/bin").join(tool);
        if exists(&p)? {
            visit(build, &p, &mut files)?
        }
    }
    Ok(rgb_rom::digest(&serde_json::to_vec(&files)?))
}

pub fn seal(stage: &Path, config: &Path, expected: Option<&str>, fresh: bool) -> Result<()> {
    let path = config.join("sm83-native.sha256");
    let actual = inventory(stage)?;
    if exists(&path)? {
        owned(&path, false)?;
        ensure!(
            fs::read_to_string(&path)?.trim() == actual,
            "managed compiler tree changed"
        );
        return Ok(());
    }
    ensure!(
        fresh || expected == Some(&actual),
        "unverified compiler tree. Reinstall from the pinned archive or use rgb setup --adopt-sha256 with a separately trusted compiler digest"
    );
    private(config)?;
    let mut f = NamedTempFile::new_in(config)?;
    writeln!(f, "{actual}")?;
    f.persist_noclobber(path)?;
    Ok(())
}
pub fn verify_stage(stage: &Path, h: &str) -> Result<bool> {
    let config = home()?.join(".config/rgb");
    if stage != base()?.join("rust-z80/build").join(h).join("stage1") {
        return Ok(false);
    }
    if exists(&config.join("sm83-native.sha256"))? {
        seal(stage, &config, None, false)?;
        return Ok(true);
    }
    // Previously enrolled installations stay usable, but the old receipt
    // cannot silently become a new trust anchor for unrecorded libraries.
    let record = json_file(config.join("sm83.json"), 1048576)
        .context("unrecorded compiler. Use rgb setup with a trusted --adopt-sha256")?;
    for path in ["bin/rustc", "rgb-toolchain.json"] {
        ensure!(
            record[format!("rust-z80/build/{h}/stage1/{path}")].is_string(),
            "incomplete legacy compiler receipt"
        );
    }
    Ok(false)
}
#[cfg(test)]
mod inventory_tests {
    use super::*;
    #[test]
    fn target_library_integrity() -> Result<()> {
        let d = tempfile::tempdir()?;
        let stage = d.path().join("stage1");
        let config = d.path().join("config");
        let libs = stage.join("lib/rustlib/sm83-nintendo-none-elf/lib");
        fs::create_dir_all(&libs)?;
        let core = libs.join("libcore-example.rlib");
        fs::write(&core, "known")?;
        assert!(seal(&stage, &config, None, false).is_err());
        assert!(seal(&stage, &config, Some("wrong"), false).is_err());
        seal(&stage, &config, Some(&inventory(&stage)?), false)?;
        fs::write(&core, "changed")?;
        assert!(seal(&stage, &config, None, false).is_err());
        assert!(seal(&stage, &config, Some(&inventory(&stage)?), false).is_err());
        Ok(())
    }
}
