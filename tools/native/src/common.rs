// SPDX-License-Identifier: MIT
use anyhow::{ensure, Context, Result};
use serde::{
    de::{self, MapAccess, SeqAccess, Visitor},
    Deserialize, Deserializer,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::{self, File},
    io::{self, Read, Seek},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};
use wait_timeout::ChildExt;

pub fn home() -> Result<PathBuf> {
    let p = PathBuf::from(env::var_os("HOME").context("Set HOME")?);
    ensure!(p.is_absolute(), "HOME must be absolute");
    Ok(p)
}
pub fn root() -> Result<PathBuf> {
    let exe = env::current_exe()?.canonicalize()?;
    let parent = exe.parent().unwrap().parent().context("missing CLI root")?;
    if parent.join("bundle.json").is_file() {
        return Ok(parent.into());
    }
    ensure!(
        option_env!("RGB_RELOCATABLE").is_none(),
        "missing bundle.json beside bin"
    );
    Ok(Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?)
}
pub fn exists(p: &Path) -> Result<bool> {
    match p.symlink_metadata() {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}
pub fn owned(p: &Path, dir: bool) -> Result<()> {
    let m = p.symlink_metadata()?;
    ensure!(
        m.uid() == rustix::process::getuid().as_raw()
            && m.mode() & 0o022 == 0
            && if dir { m.is_dir() } else { m.is_file() },
        "expected private user-owned path without symlinks: {}",
        p.display()
    );
    Ok(())
}
pub fn private(p: &Path) -> Result<()> {
    fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(p)?;
    owned(p, true)
}
pub fn publish(src: &Path, dest: &Path) -> Result<()> {
    use rustix::fs::{renameat_with, RenameFlags, CWD};
    renameat_with(CWD, src, CWD, dest, RenameFlags::NOREPLACE)?;
    Ok(())
}
pub fn regular(p: &Path) -> Result<File> {
    let f = File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_NOCTTY)
        .open(p)
        .with_context(|| format!("opening {}", p.display()))?;
    ensure!(
        f.metadata()?.is_file(),
        "expected a regular file at {}",
        p.display()
    );
    Ok(f)
}
pub fn bounded(f: File, max: u64) -> Result<Vec<u8>> {
    let m = f.metadata()?;
    ensure!(
        m.is_file() && m.len() <= max,
        "expected a regular file up to {max} bytes"
    );
    let mut v = Vec::new();
    (&f).take(max + 1).read_to_end(&mut v)?;
    let after = f.metadata()?;
    ensure!(
        v.len() as u64 == m.len() && m.len() == after.len() && m.modified()? == after.modified()?,
        "file changed while reading"
    );
    Ok(v)
}
pub fn read(p: impl AsRef<Path>, max: u64) -> Result<Vec<u8>> {
    bounded(regular(p.as_ref())?, max)
}
pub fn hash(p: &Path) -> Result<String> {
    let mut h = Sha256::new();
    let mut f = File::open(p)?;
    let mut buf = [0u8; 65536];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}
pub fn relative(s: &str) -> bool {
    s.split('/')
        .all(|p| !matches!(p, "" | "." | "..") && !p.contains(['\\', '\0']))
}
pub fn simple(s: &str, n: usize) -> bool {
    (1..=n).contains(&s.len())
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}
pub fn run(c: &mut Command) -> Result<()> {
    let status = c
        .status()
        .with_context(|| format!("running {:?}", c.get_program()))?;
    ensure!(status.success(), "{:?} failed ({status})", c.get_program());
    Ok(())
}
// Temporary files avoid pipe deadlock while enforcing a deadline on probes.
pub fn capture(c: &mut Command, seconds: u64) -> Result<(bool, File, File)> {
    let mut out = tempfile::tempfile()?;
    let mut err = tempfile::tempfile()?;
    let mut child = c
        .stdout(out.try_clone()?)
        .stderr(err.try_clone()?)
        .spawn()
        .with_context(|| format!("running {:?}", c.get_program()))?;
    let Some(status) = child.wait_timeout(Duration::from_secs(seconds))? else {
        let _ = child.kill();
        child.wait()?;
        anyhow::bail!("{:?} timed out", c.get_program())
    };
    err.rewind()?;
    out.rewind()?;
    Ok((status.success(), out, err))
}
pub fn probe(c: &mut Command, seconds: u64) -> Result<String> {
    let (ok, out, err) = capture(c, seconds)?;
    ensure!(
        ok,
        "{:?} failed: {}",
        c.get_program(),
        String::from_utf8_lossy(&bounded(err, 1024 * 1024)?)
    );
    Ok(String::from_utf8(bounded(out, 32 * 1024 * 1024)?)?
        .trim_end()
        .into())
}
// serde_json::Value normally accepts repeated keys. Reject them at every depth.
struct Unique(Value);
impl<'de> Deserialize<'de> for Unique {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct Strict;
        impl<'de> Visitor<'de> for Strict {
            type Value = Unique;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("JSON with unique fields")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Unique, A::Error> {
                let mut map = serde_json::Map::new();
                while let Some((k, Unique(v))) = a.next_entry::<String, Unique>()? {
                    if map.insert(k, v).is_some() {
                        return Err(de::Error::custom("duplicate JSON field"));
                    }
                }
                Ok(Unique(map.into()))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Unique, A::Error> {
                let mut v = vec![];
                while let Some(Unique(x)) = a.next_element()? {
                    v.push(x)
                }
                Ok(Unique(v.into()))
            }
            fn visit_str<E>(self, v: &str) -> Result<Unique, E> {
                Ok(Unique(v.into()))
            }
            fn visit_bool<E>(self, v: bool) -> Result<Unique, E> {
                Ok(Unique(v.into()))
            }
            fn visit_u64<E>(self, v: u64) -> Result<Unique, E> {
                Ok(Unique(v.into()))
            }
            fn visit_i64<E>(self, v: i64) -> Result<Unique, E> {
                Ok(Unique(v.into()))
            }
            fn visit_f64<E>(self, v: f64) -> Result<Unique, E> {
                Ok(Unique(v.into()))
            }
            fn visit_unit<E>(self) -> Result<Unique, E> {
                Ok(Unique(Value::Null))
            }
        }
        d.deserialize_any(Strict)
    }
}
pub fn parse(bytes: &[u8]) -> Result<Value> {
    Ok(serde_json::from_slice::<Unique>(bytes)?.0)
}
pub fn json_file(p: impl AsRef<Path>, max: u64) -> Result<Value> {
    parse(&read(p, max)?)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict() {
        assert!(parse(br#"{"k":[{"a":0,"a":1}]}"#).is_err());
        for bad in ["../b", "a//b", "/abc", "a/./b"] {
            assert!(!relative(bad))
        }
    }
    #[test]
    fn no_links_or_oversize() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("a");
        fs::write(&p, "abc").unwrap();
        assert!(read(&p, 2).is_err());
        let l = t.path().join("link");
        std::os::unix::fs::symlink(&p, &l).unwrap();
        assert!(read(l, 3).is_err())
    }
}
