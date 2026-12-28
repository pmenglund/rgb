// SPDX-License-Identifier: MIT
use crate::{
    common::*,
    toolchain::{host, lock, override_path},
};
use anyhow::{ensure, Context, Result};
use serde_json::json;
use std::{
    collections::BTreeMap,
    env,
    fs::{self, File},
    io::Write,
    os::unix::fs::{symlink, PermissionsExt},
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::NamedTempFile;

const INPUTS: &str = include_str!("../distribution.txt");
type Files = BTreeMap<String, (Vec<u8>, bool)>;

fn add(files: &mut Files, name: &str, data: Vec<u8>, exec: bool) -> Result<()> {
    ensure!(
        relative(name)
            && !files.contains_key(name)
            && ![".gb", ".gbc", ".sav", ".ram", ".dylib", ".so", ".a"]
                .iter()
                .any(|s| name.ends_with(s)),
        "unexpected distribution file {name}"
    );
    for prefix in ["Users", "var/folders", "home"] {
        let pattern = format!("/{prefix}/");
        ensure!(
            !data.windows(pattern.len()).any(|w| w == pattern.as_bytes()),
            "personal build path in {name}"
        );
    }
    files.insert(name.into(), (data, exec));
    Ok(())
}
fn source(root: &Path) -> Result<Files> {
    let mut files = Files::new();
    for name in INPUTS.lines() {
        let p = root.join(name);
        ensure!(p.canonicalize()? == p, "symlinked source {name}");
        let data = read(&p, 16777216)?;
        if !name.ends_with(".bin") && !name.ends_with(".png") {
            std::str::from_utf8(&data)?;
            ensure!(!data.contains(&0), "unexpected binary input {name}")
        }
        add(
            &mut files,
            name,
            data,
            p.metadata()?.permissions().mode() & 0o111 != 0,
        )?;
    }
    Ok(files)
}
// Ask Cargo which crates were actually linked, including the separately
// pinned cargo-gb workspace. Don't include registry paths in the archive.
fn notices(files: &mut Files, log: &str) -> Result<()> {
    for line in log.lines().filter(|s| s.starts_with('{')) {
        let j = parse(line.as_bytes())?;
        if j["reason"] != "compiler-artifact"
            || !j["package_id"]
                .as_str()
                .is_some_and(|s| s.starts_with("registry+"))
        {
            continue;
        }
        let path = Path::new(j["manifest_path"].as_str().context("missing manifest")?)
            .parent()
            .unwrap();
        let name = path
            .file_name()
            .unwrap()
            .to_str()
            .context("invalid package")?;
        let prefix = format!("LICENSES/dependencies/{name}");
        if files.contains_key(&format!("{prefix}/Cargo.toml")) {
            continue;
        }
        let manifest = read(path.join("Cargo.toml"), 1048576)?;
        add(files, &format!("{prefix}/Cargo.toml"), manifest, false)?;
        let mut count = 0;
        for entry in fs::read_dir(path)? {
            let p = entry?.path();
            let n = p.file_name().unwrap().to_string_lossy();
            if p.is_file()
                && ["LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT"]
                    .iter()
                    .any(|s| n.to_ascii_uppercase().starts_with(s))
            {
                add(files, &format!("{prefix}/{n}"), read(&p, 4194304)?, false)?;
                count += 1;
            }
        }
        // The published number_prefix crate carries its MIT declaration and
        // authors in Cargo.toml only. Flag this exception for distribution review.
        ensure!(
            count > 0 || name == "number_prefix-0.4.0",
            "missing license for {name}"
        );
    }
    Ok(())
}
fn binaries(root: &Path, files: &mut Files, offline: bool) -> Result<()> {
    let work = tempfile::tempdir()?;
    let temp = work.path().canonicalize()?;
    let cargo = override_path("CARGO_HOME")
        .unwrap_or(home()?.join(".cargo"))
        .canonicalize()?;
    let mut flags = Vec::new();
    for (path, label) in [(root, "/rgb"), (&cargo, "/cargo"), (&temp, "/build")] {
        flags.push(format!("--remap-path-prefix={}={label}", path.display()));
    }
    let gb = lock().rust_gb;
    let pack = temp.join("packager");
    let target = temp.join("target");
    for args in [
        vec![
            "build",
            "--release",
            "--manifest-path",
            "tools/native/Cargo.toml",
        ],
        vec![
            "install",
            "--root",
            pack.to_str().unwrap(),
            "--git",
            &gb.repository,
            "--rev",
            &gb.commit,
            "cargo-gb",
        ],
    ] {
        let mut c = Command::new("cargo");
        c.current_dir(root)
            .args(args)
            .args(["--locked", "--message-format=json"])
            .env("CARGO_ENCODED_RUSTFLAGS", flags.join("\x1f"))
            .env("CARGO_TARGET_DIR", &target)
            .env("RGB_RELOCATABLE", "1")
            .env("TMPDIR", &temp);
        if offline {
            c.arg("--offline");
        }
        notices(files, &probe(&mut c, 1800)?)?;
    }
    crate::toolchain::packager(&pack.join("bin/cargo-gb"))?;
    add(
        files,
        "bin/rgb",
        read(target.join("release/rgb"), 128 << 20)?,
        true,
    )?;
    for n in ["bin/cargo-gb", ".crates2.json"] {
        add(
            files,
            n,
            read(pack.join(n), 128 << 20)?,
            n.starts_with("bin/"),
        )?
    }
    Ok(())
}
fn manifest(host: &str, files: &Files) -> Result<Vec<u8>> {
    let hashes: BTreeMap<_, _> = files
        .iter()
        .map(|(n, (v, _))| (n, rgb_rom::digest(v)))
        .collect();
    Ok(serde_json::to_vec_pretty(
        &json!({"host":host,"files":hashes}),
    )?)
}
fn archive(out: &Path, host: &str, mut files: Files) -> Result<PathBuf> {
    private(out)?;
    let dest = out.join(format!("rgb-{host}.tar.gz"));
    files.insert("bundle.json".into(), (manifest(host, &files)?, false));
    let mut f = NamedTempFile::new_in(out)?;
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
        &mut f,
        flate2::Compression::default(),
    ));
    for (n, (data, exec)) in files {
        let mut h = tar::Header::new_gnu();
        h.set_size(data.len() as u64);
        h.set_mode(if exec { 0o755 } else { 0o644 });
        h.set_mtime(0);
        h.set_uid(0);
        h.set_gid(0);
        h.set_cksum();
        tar.append_data(&mut h, format!("rgb/{n}"), &data[..])?;
    }
    tar.into_inner()?.finish()?;
    f.as_file().sync_all()?;
    f.persist_noclobber(&dest)?;
    Ok(dest)
}
pub fn package(root: &Path, out: &Path, sources: bool, offline: bool) -> Result<()> {
    let h = if sources {
        "source".to_owned()
    } else {
        host()?
    };
    let mut files = source(root)?;
    let guide = files
        .get("docs/SOURCE_INSTALL.md")
        .context("missing source guide")?
        .clone();
    files.insert("README.md".into(), guide);
    if !sources {
        binaries(root, &mut files, offline)?
    }
    let p = archive(out, &h, files)?;
    println!("{}  {}", hash(&p)?, p.display());
    Ok(())
}
fn platform() -> Result<&'static str> {
    match (env::consts::OS, env::consts::ARCH) {
        ("macos", "aarch64") => Ok("aarch64-apple-darwin"),
        ("linux", "x86_64") => Ok("x86_64-unknown-linux-gnu"),
        _ => anyhow::bail!("unsupported host"),
    }
}
// Only replace the symlink created by a previous RGB installer. Both the
// Python and native installers use the manifest digest as the version ID.
fn previous(base: &Path, link: &Path) -> Result<PathBuf> {
    let target = fs::read_link(link).context("upgrade requires a managed RGB symlink")?;
    let dir = target
        .parent()
        .and_then(Path::parent)
        .context("invalid RGB link")?;
    ensure!(
        dir.parent() == Some(base)
            && (target == dir.join("tools/rgb") || target == dir.join("bin/rgb")),
        "refusing to replace an unrelated link"
    );
    owned(dir, true)?;
    owned(target.parent().unwrap(), true)?;
    owned(&target, false)?;
    let receipt = dir.join("bundle.json");
    owned(&receipt, false)?;
    let bytes = read(receipt, 4194304)?;
    let bundle = parse(&bytes)?;
    ensure!(
        dir == base.join(format!("cli-{}", &rgb_rom::digest(&bytes)[..16]))
            && (bundle["host"] == "source" || bundle["host"] == platform()?)
            && bundle["files"]["tools/rgb"].is_string()
            && crate::toolchain::executable(&target),
        "invalid previous installation"
    );
    let entry = if target == dir.join("tools/rgb") {
        "tools/rgb"
    } else {
        "bin/rgb"
    };
    // Source installations build bin/rgb locally, outside the archive manifest.
    if entry != "bin/rgb" || bundle["host"] != "source" {
        ensure!(
            bundle["files"][entry] == hash(&target)?,
            "previous launcher checksum mismatch"
        );
    }
    Ok(target)
}

pub fn install(root: &Path, prefix: &Path, upgrade: bool) -> Result<()> {
    let receipt = root.join("bundle.json");
    let manifest = if exists(&receipt)? {
        read(receipt, 4194304)?
    } else {
        ensure!(root.join(".git").exists(), "missing bundle.json");
        manifest("source", &source(root)?)?
    };
    let bundle = parse(&manifest)?;
    let source = bundle["host"] == "source";
    ensure!(source || bundle["host"] == platform()?, "wrong bundle host");
    let files = bundle["files"]
        .as_object()
        .context("missing bundle files")?;
    ensure!(
        INPUTS.lines().all(|n| files.contains_key(n))
            && (source
                || ["bin/rgb", "bin/cargo-gb", ".crates2.json"]
                    .iter()
                    .all(|n| files.contains_key(*n))),
        "incomplete bundle"
    );
    let base = prefix.join("share/rgb");
    let link = prefix.join("bin/rgb");
    let dest = base.join(format!("cli-{}", &rgb_rom::digest(&manifest)[..16]));
    private(&base)?;
    private(link.parent().unwrap())?;
    let guard = File::open(&base)?;
    rustix::fs::flock(&guard, rustix::fs::FlockOperation::NonBlockingLockExclusive)
        .context("another installation is running")?;
    let old = if upgrade {
        Some(previous(&base, &link)?)
    } else {
        ensure!(
            !exists(&link)?,
            "existing command at {}. Use install --upgrade for a managed RGB installation",
            link.display()
        );
        None
    };
    ensure!(
        !exists(&dest)?,
        "version already installed at {}",
        dest.display()
    );
    let work = tempfile::tempdir_in(&base)?;
    let stage = work.path().join("rgb");
    private(&stage)?;
    for (name, want) in files {
        ensure!(
            relative(name) && name != "bundle.json" && (!source || !name.starts_with("bin/")),
            "unexpected bundle path {name}"
        );
        let src = root.join(name);
        ensure!(src.canonicalize()? == src, "symlinked bundle entry {name}");
        let bytes = read(&src, 128 << 20)?;
        ensure!(
            *want == rgb_rom::digest(&bytes),
            "checksum mismatch for {name}"
        );
        let p = stage.join(name);
        fs::create_dir_all(p.parent().unwrap())?;
        let mut f = File::create_new(&p)?;
        f.write_all(&bytes)?;
        f.set_permissions(fs::Permissions::from_mode(
            if src.metadata()?.permissions().mode() & 0o111 != 0 {
                0o700
            } else {
                0o600
            },
        ))?;
    }
    fs::write(stage.join("bundle.json"), manifest)?;
    if source {
        fs::create_dir(stage.join("bin"))?;
        fs::copy(env::current_exe()?, stage.join("bin/rgb"))?;
    }
    ensure!(
        crate::toolchain::executable(&stage.join("bin/rgb")),
        "missing executable rgb"
    );
    let pending = work.path().join("command");
    symlink(dest.join("bin/rgb"), &pending)?;
    publish(&stage, &dest)?;
    let switch = || -> Result<()> {
        if let Some(target) = old {
            ensure!(fs::read_link(&link)? == target, "installation changed");
            fs::rename(&pending, &link)?;
            println!("Previous command retained at {}", target.display());
            Ok(())
        } else {
            publish(&pending, &link)
        }
    };
    if let Err(e) = switch() {
        let _ = publish(&dest, &stage);
        return Err(e);
    }
    println!("Installed {}", link.display());
    if crate::toolchain::path_matches(&link) {
        println!("Run rgb setup and rgb doctor.");
    } else {
        println!("PATH does not select this file directly.");
        crate::toolchain::show_cli_selection(&link);
        println!("  \"$RGB_CLI\" setup\n  \"$RGB_CLI\" doctor");
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reproducible_archive() -> Result<()> {
        let t = tempfile::tempdir()?;
        let f = Files::from([("x".into(), (vec![1], false))]);
        let a = archive(&t.path().join("a"), "source", f.clone())?;
        let b = archive(&t.path().join("b"), "source", f.clone())?;
        assert_eq!(hash(&a)?, hash(&b)?);
        assert!(archive(&t.path().join("a"), "source", f).is_err());
        Ok(())
    }
}
