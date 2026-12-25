//! Compatible with the verifier's shared flock. Only replace named outputs,
//! commit the manifest last, and keep hard links for rollback.
use super::*;
use std::{
    io,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
};

pub const ELF: &str = "rgb-multicart.elf";
pub const ROM: &str = "rgb-multicart.gbc";
pub const DESCRIPTOR: &str = "rgb-multicart.inspect.json";
const FILES: [&str; 4] = [ELF, ROM, DESCRIPTOR, "manifest.json"];

fn regular(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() => Ok(true),
        Ok(_) => Err(format!("expected a regular file at {}", path.display()).into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

fn check(dir: &Path, expected: &Value) -> Result<()> {
    let record: Value = serde_json::from_slice(&fs::read(dir.join("manifest.json"))?)?;
    if &record != expected || !record["inspect"].is_boolean() || !record["save"].is_boolean() {
        return Err("inconsistent multicart manifest".into());
    }
    for (file, key) in [
        (ROM, "rom_sha256"),
        (ELF, "elf_sha256"),
        (DESCRIPTOR, "inspect_sha256"),
    ] {
        let path = dir.join(file);
        let exists = regular(&path)?;
        if file == DESCRIPTOR && record["inspect"] == false {
            if exists || record.get(key).is_some() {
                return Err("stale inspection descriptor".into());
            }
            continue;
        }
        let bytes = fs::read(path)?;
        if digest(&bytes) != record[key] {
            return Err(format!("inconsistent {file}").into());
        }
        if file == DESCRIPTOR
            && serde_json::from_slice::<Value>(&bytes)?["rom_sha256"] != record["rom_sha256"]
        {
            return Err("inspection descriptor belongs to another cartridge".into());
        }
    }
    Ok(())
}

pub fn install(src: &Path, out: &Path, readonly: bool) -> Result<()> {
    fs::create_dir_all(out)?;
    let lock = out.join(".build.lock");
    regular(&lock)?;
    let guard = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_NOCTTY)
        .open(lock)?;
    if !guard.metadata()?.is_file() {
        return Err("expected a regular publication lock".into());
    }
    guard.lock()?;
    let stage = out.join(format!(".stage-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&stage)?;
    let mut preserve = false;
    let result = publish(src, out, &stage, readonly, &mut preserve);
    if preserve {
        return Err(format!(
            "rollback failed, recovery files in {}: {}",
            stage.display(),
            result.unwrap_err()
        )
        .into());
    }
    let cleanup = fs::remove_dir_all(&stage);
    result?;
    Ok(cleanup?)
}

fn publish(
    src: &Path,
    out: &Path,
    stage: &Path,
    readonly: bool,
    preserve: &mut bool,
) -> Result<()> {
    let record: Value = serde_json::from_slice(&fs::read(src.join("manifest.json"))?)?;
    for name in FILES {
        if name != DESCRIPTOR || regular(&src.join(name))? {
            fs::copy(src.join(name), stage.join(name))?;
            if readonly {
                fs::set_permissions(stage.join(name), fs::Permissions::from_mode(0o400))?;
            }
        }
        if regular(&out.join(name))? {
            fs::hard_link(out.join(name), stage.join(format!("old-{name}")))?;
        }
    }
    check(stage, &record)?;
    commit(out, stage, &record, preserve)
}

fn commit(out: &Path, stage: &Path, record: &Value, preserve: &mut bool) -> Result<()> {
    let mut done = vec![];
    let result = (|| -> Result<()> {
        for name in FILES {
            if name == DESCRIPTOR && !stage.join(name).exists() {
                if !out.join(name).exists() {
                    continue;
                }
                fs::remove_file(out.join(name))?;
            } else {
                fs::rename(stage.join(name), out.join(name))?;
            }
            done.push(name);
        }
        check(out, record)
    })();
    if result.is_err() {
        *preserve = true;
        for name in done.into_iter().rev() {
            let old = stage.join(format!("old-{name}"));
            if old.exists() {
                fs::rename(old, out.join(name))?;
            } else {
                fs::remove_file(out.join(name))?;
            }
        }
        *preserve = false;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restores_files_and_stale_descriptor_when_manifest_rename_fails() -> Result<()> {
        let out = env::temp_dir().join(format!("rgb-publish-test-{}", std::process::id()));
        fs::create_dir(&out)?;
        let stage = out.join("stage");
        fs::create_dir(&stage)?;
        for name in FILES {
            fs::write(out.join(name), "before")?;
            fs::hard_link(out.join(name), stage.join(format!("old-{name}")))?;
        }
        for name in [ELF, ROM] {
            fs::write(stage.join(name), "after")?;
        }
        // Simulate loss of the last staged file after validation.
        let mut preserve = false;
        assert!(commit(&out, &stage, &json!({}), &mut preserve).is_err());
        assert!(!preserve);
        for name in FILES {
            assert_eq!(fs::read(out.join(name))?, b"before");
        }
        fs::remove_dir_all(out)?;
        Ok(())
    }
}
