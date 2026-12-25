// SPDX-License-Identifier: MIT
use crate::{common::*, toolchain::*};
use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use std::{
    fs::{self, File},
    io::{self, Read, Seek},
    os::unix::fs::PermissionsExt,
    path::Path,
    time::Duration,
};
#[derive(Deserialize)]
struct Pin {
    release: String,
    file: String,
    sha256: String,
    bytes: u64,
}
fn pin(host: &str) -> Result<Pin> {
    let pins = parse(include_bytes!("../../../reference/prebuilt.json"))?;
    let p: Pin = serde_json::from_value(pins[host].clone())?;
    let safe = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
    };
    ensure!(
        pins["rust"] == lock().rust.commit
            && pins["llvm"] == lock().llvm.commit
            && safe(&p.release)
            && p.file.strip_suffix(".tar.gz").is_some_and(safe)
            && p.sha256.len() == 64
            && p.sha256.bytes().all(|b| b.is_ascii_hexdigit())
            && (1..=512 * 1024 * 1024).contains(&p.bytes),
        "invalid SM83 pin"
    );
    Ok(p)
}
fn authenticate(source: impl Read, p: &Pin, dest: &Path) -> Result<File> {
    let mut f = File::options()
        .create_new(true)
        .read(true)
        .write(true)
        .open(dest)?;
    ensure!(
        io::copy(&mut source.take(p.bytes + 1), &mut f)? == p.bytes,
        "wrong archive length"
    );
    f.rewind()?;
    ensure!(hash(dest)? == p.sha256, "wrong SM83 SHA-256");
    Ok(f)
}
fn download(p: &Pin, dest: &Path) -> Result<File> {
    let agent = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(5)
        .timeout_global(Some(Duration::from_secs(600)))
        .build()
        .new_agent();
    let url = format!(
        "https://github.com/pmenglund/rgb/releases/download/{}/{}",
        p.release, p.file
    );
    let mut response = agent.get(url).call().context("compiler download failed")?;
    ensure!(response.status() == 200, "unexpected download response");
    authenticate(response.body_mut().as_reader(), p, dest)
}
fn unpack(stream: impl Read, work: &Path, h: &str) -> Result<()> {
    let prefix = format!("rust-z80/build/{h}/");
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(stream));
    let mut left = 2u64 << 30;
    for (i, item) in archive.entries()?.enumerate() {
        let mut e = item?;
        let name = String::from_utf8(e.path_bytes().into_owned())?;
        let mode = e.header().mode()?;
        let allow = name.starts_with("notices/")
            || name.starts_with(&format!("{prefix}stage1/"))
            || ["nm", "size", "objdump"]
                .iter()
                .any(|t| name == format!("{prefix}llvm/bin/llvm-{t}"));
        ensure!(
            allow
                && relative(&name)
                && i < 10000
                && e.header().entry_type().is_file()
                && matches!(mode, 0o644 | 0o755)
                && e.size() <= left,
            "unexpected archive entry {name:?}"
        );
        left -= e.size();
        let path = work.join(name);
        fs::create_dir_all(path.parent().unwrap())?;
        let mut f = File::create_new(path)?;
        ensure!(io::copy(&mut e, &mut f)? == e.size(), "truncated archive");
        f.set_permissions(fs::Permissions::from_mode(mode))?;
    }
    Ok(())
}
pub fn install(base: &Path, h: &str, offline: bool) -> Result<()> {
    let p = pin(h)?;
    let cache = base.join("downloads");
    private(&cache)?;
    let source = cache.join(&p.file);
    let work = tempfile::tempdir_in(base)?;
    let w = work.path();
    let dest = w.join("verified");
    let missing = !exists(&source)?;
    let f = if missing {
        ensure!(!offline, "missing cached {}", p.file);
        download(&p, &dest)?
    } else {
        owned(&source, false)?;
        authenticate(regular(&source)?, &p, &dest)?
    };
    unpack(f, w, h)?;
    for name in [
        "rust/COPYRIGHT",
        "rust/LICENSE-APACHE",
        "rust/LICENSE-MIT",
        "llvm/LICENSE.TXT",
        "llvm/compiler-rt/lib/builtins/sm83/LICENSE",
    ] {
        ensure!(
            regular(&w.join("notices").join(name))?.metadata()?.len() > 0,
            "empty compiler notice"
        )
    }
    let dir = w.join("rust-z80");
    let build = dir.join("build").join(h);
    for tool in ["llvm-nm", "llvm-size"] {
        ensure!(
            executable(&build.join("llvm/bin").join(tool)),
            "missing {tool}"
        )
    }
    compiler(&build.join("stage1"), h)?;
    fs::rename(w.join("notices"), dir.join("notices"))?;
    if missing {
        fs::hard_link(dest, source)?
    }
    publish(&dir, &base.join("rust-z80"))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn authenticated() {
        let t = tempfile::tempdir().unwrap();
        let mut p = pin("aarch64-apple-darwin").unwrap();
        p.bytes = 3;
        p.sha256 = rgb_rom::digest(b"abc");
        for (i, s) in ["abcd", "ab", "bad", "abc"].iter().enumerate() {
            assert_eq!(
                authenticate(s.as_bytes(), &p, &t.path().join(i.to_string())).is_ok(),
                i == 3
            )
        }
    }
    #[test]
    fn unsafe_tar() {
        for (name, kind) in [
            ("notices/link", tar::EntryType::Symlink),
            ("bin/start", tar::EntryType::Regular),
            ("notices/file", tar::EntryType::Regular),
        ] {
            let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
                Vec::new(),
                flate2::Compression::fast(),
            ));
            let mut header = tar::Header::new_gnu();
            header.set_mode(0o644);
            header.set_entry_type(kind);
            header.set_size(1);
            tar.append_data(&mut header, name, &b"x"[..]).unwrap();
            let data = tar.into_inner().unwrap().finish().unwrap();
            let d = tempfile::tempdir().unwrap();
            assert_eq!(
                unpack(&data[..], d.path(), "host").is_ok(),
                name == "notices/file"
            );
        }
    }
}
