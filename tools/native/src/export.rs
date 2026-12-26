// SPDX-License-Identifier: MIT
//! Local game archives have a separate allowlist from the RGB tools bundle.
use crate::{cartridge, common::*, project, protocol, scenario};
use anyhow::{ensure, Context, Result};
use rgb_rom::digest;
use serde_json::json;
use std::{io::Write, path::Path};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};

const NOTICE: &str = "Local game package. Before sharing, review the game, artwork, licences and cartridge header. RGB has not established redistribution rights for the startup logo at 0x104–0x133.\n";

pub fn export(dest: &Path) -> Result<()> {
    ensure!(
        dest.extension().is_some_and(|e| e == "zip"),
        "expected a .zip destination"
    );
    ensure!(!exists(dest)?, "export already exists: {}", dest.display());
    ensure!(
        project::version()? == 2,
        "export needs a project with rgb.toml"
    );
    let built = project::build(project::Mode::Release)?;
    let (path, expected) = cartridge::project_rom()?;
    let rom = read(&path, protocol::CAPACITY as u64)?;
    let sha = digest(&rom);
    ensure!(
        expected.as_ref() == Some(&sha) && read(&built, protocol::CAPACITY as u64)? == rom,
        "cartridge changed during export"
    );
    protocol::validate(&rom)?;
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .context("missing cartridge name")?;
    let title = std::str::from_utf8(&rom[0x134..0x143])?.trim_end_matches('\0');
    let target = match rom[0x143] {
        0xc0 => "cgb",
        0x80 => "hybrid",
        _ => "dmg",
    };
    let metadata = json!({"version":1,"title":title,"target":target,"file":name,
        "bytes":rom.len(),"mapper":rom[0x147],"rom_sha256":sha,
        "artwork":"preview.png","instructions":"PLAY.md"});
    let mut m = scenario::machine(rom.clone())?;
    // Only the production cartridge, with blank RAM and no inspection overlay.
    for _ in 0..600 {
        if m.frames() >= 60 {
            break;
        }
        scenario::tick(&mut m, 0)?;
        m.discard_audio();
    }
    ensure!(m.frames() >= 60, "could not capture 60 production frames");
    let preview = rgb_studio::picture(&m).map_err(|e| anyhow::anyhow!("{e}"))?;
    let play = if exists(Path::new("PLAY.md"))? {
        let data = read("PLAY.md", 65536)?;
        ensure!(
            !std::str::from_utf8(&data)?.trim().is_empty(),
            "empty PLAY.md"
        );
        data
    } else {
        format!("# {title}\n\nOpen {name} in a compatible Game Boy emulator. Use the directional pad, A, B, Start and Select.\n").into_bytes()
    };
    ensure!(
        !Path::new("LICENSES").is_symlink(),
        "symlinked LICENSES directory"
    );
    let mut files = vec![
        (name, rom),
        ("game.json", serde_json::to_vec_pretty(&metadata)?),
        ("preview.png", preview),
        ("PLAY.md", play),
        ("NOTICE.txt", NOTICE.as_bytes().to_vec()),
    ];
    for file in [
        "LICENSE",
        "LICENSES/Rust-GB-MIT.txt",
        "LICENSES/Rust-MIT.txt",
        "LICENSES/SM83-builtins.txt",
    ] {
        let data = read(file, 1 << 20)?;
        ensure!(!data.is_empty(), "missing notice {file}");
        files.push((file, data));
    }
    archive(dest, &files)?;
    println!("Exported {} · ROM SHA-256 {sha}", dest.display());
    eprint!("{NOTICE}");
    Ok(())
}

fn archive(dest: &Path, files: &[(&str, Vec<u8>)]) -> Result<()> {
    let dir = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    let mut zip = ZipWriter::new(&mut tmp);
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored)
        .last_modified_time(zip::DateTime::default())
        .unix_permissions(0o644);
    let mut sums = String::new();
    for (file, data) in files {
        zip.start_file(*file, options)?;
        zip.write_all(data)?;
        sums.push_str(&format!("{}  {file}\n", digest(data)));
    }
    zip.start_file("SHA256SUMS", options)?;
    zip.write_all(sums.as_bytes())?;
    zip.finish()?.as_file().sync_all()?;
    tmp.persist_noclobber(dest)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deterministic_no_clobber() -> Result<()> {
        let d = tempfile::tempdir()?;
        let a = d.path().join("a.zip");
        let b = d.path().join("b.zip");
        let data = [("PLAY.md", b"Go".to_vec())];
        archive(&a, &data)?;
        archive(&b, &data)?;
        assert!(archive(&b, &[]).is_err());
        assert_eq!(read(a, 1024)?, read(b, 1024)?);
        Ok(())
    }
}
