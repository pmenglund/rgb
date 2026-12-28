// SPDX-License-Identifier: MIT
use crate::{common::*, managed};
use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    env,
    ffi::OsString,
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Deserialize)]
pub struct Revision {
    pub repository: String,
    pub commit: String,
    pub stage0_commit: Option<String>,
}
#[derive(Deserialize)]
pub struct Lock {
    pub target: String,
    pub rust: Revision,
    pub rust_gb: Revision,
    pub llvm: Revision,
    pub emulator: Value,
}
pub fn lock() -> Lock {
    serde_json::from_str(include_str!("../../../reference/rust-target.json")).unwrap()
}
pub fn executable(p: &Path) -> bool {
    p.metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}
pub fn which(name: &str) -> Result<PathBuf> {
    env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .map(|p| p.join(name))
        .find(|p| executable(p))
        .with_context(|| format!("{name} missing from PATH"))
}
pub fn host() -> Result<String> {
    let v = probe(Command::new("rustc").arg("-vV"), 30)?;
    let h = v
        .lines()
        .find_map(|s| s.strip_prefix("host: "))
        .context("missing Rust host")?;
    ensure!(
        matches!(h, "aarch64-apple-darwin" | "x86_64-unknown-linux-gnu"),
        "unsupported host {h}"
    );
    Ok(h.into())
}
pub fn version(name: &str) -> Result<String> {
    let v = probe(Command::new(which(name)?).arg("--version"), 30)?;
    let mut nums = v
        .split_whitespace()
        .nth(1)
        .context("unknown version")?
        .split('.');
    let mut num = || -> Result<u32> { Ok(nums.next().context("missing version")?.parse()?) };
    ensure!(
        v.starts_with(&format!("{name} ")) && (num()?, num()?) >= (1, 89),
        "requires Rust and Cargo 1.89+, found {v}"
    );
    Ok(v)
}
pub fn manifest(stage: &Path, host: &str) -> Result<()> {
    let l = lock();
    let doc = json_file(stage.join("rgb-toolchain.json"), 1048576)?;
    ensure!(
        doc["rust"] == l.rust.commit && doc["llvm"] == l.llvm.commit,
        "compiler revisions differ from lock"
    );
    let mut files = std::collections::HashSet::new();
    for line in doc["checksums"]
        .as_str()
        .context("no compiler checksums")?
        .lines()
    {
        let (want, path) = line.split_once("  ").context("bad checksum entry")?;
        ensure!(
            relative(path)
                && (path.starts_with("lib/") || path.starts_with("bin/"))
                && files.insert(path)
                && hash(&stage.join(path))? == want,
            "invalid compiler checksum for {path}"
        );
    }
    ensure!(
        files.contains("bin/rustc") && files.iter().any(|p| p.starts_with("lib/librustc_driver-")),
        "missing compiler checksum"
    );
    for name in ["gcc-ld/ld.lld", "rust-lld", "llvm-ar"] {
        ensure!(
            files.contains(format!("lib/rustlib/{host}/bin/{name}").as_str()),
            "missing {name} checksum"
        )
    }
    ensure!(
        fs::read_dir(stage.join("lib/rustlib").join(l.target).join("lib"))?
            .flatten()
            .any(|e| {
                let name = e.file_name();
                let s = name.to_string_lossy();
                s.starts_with("libcore-") && s.ends_with(".rlib") && e.path().is_file()
            }),
        "missing SM83 core"
    );
    Ok(())
}
pub fn compiler(stage: &Path, h: &str) -> Result<()> {
    manifest(stage, h)?;
    let rustc = stage.join("bin/rustc");
    let v = probe(Command::new(&rustc).arg("-vV"), 30)?;
    let sys = probe(Command::new(&rustc).args(["--print", "sysroot"]), 30)?;
    ensure!(
        v.lines().any(|s| s == format!("host: {h}"))
            && v.lines()
                .any(|s| s == format!("commit-hash: {}", lock().rust.commit))
            && stage.canonicalize()? == fs::canonicalize(sys)?,
        "wrong compiler host, commit or sysroot"
    );
    Ok(())
}
pub fn packager(bin: &Path) -> Result<()> {
    let file = bin
        .parent()
        .and_then(Path::parent)
        .context("bad packager path")?
        .join(".crates2.json");
    let record = json_file(file, 4194304)?;
    let suffix = format!("#{})", lock().rust_gb.commit);
    ensure!(
        executable(bin)
            && record["installs"]
                .as_object()
                .is_some_and(|m| m.iter().any(|(k, v)| k.starts_with("cargo-gb ")
                    && k.ends_with(&suffix)
                    && v["bins"]
                        .as_array()
                        .is_some_and(|a| a.iter().any(|s| s == "cargo-gb")))),
        "cargo-gb revision mismatch"
    );
    Ok(())
}
pub struct Target {
    pub stage: PathBuf,
    pub sealed: bool,
    pub gb: PathBuf,
    pub llvm: PathBuf,
    path: OsString,
}
impl Target {
    pub fn discover() -> Result<Self> {
        managed::check(false)?;
        let h = host()?;
        let b = managed::base()?;
        let mut stage = b.join("rust-z80/build").join(&h).join("stage1");
        let pinned = probe(Command::new("rustc").arg("-vV"), 30)?
            .lines()
            .any(|s| s == format!("commit-hash: {}", lock().rust.commit));
        let managed = !pinned && executable(&stage.join("bin/rustc"));
        if !managed {
            stage = probe(Command::new("rustc").args(["--print", "sysroot"]), 30)?.into()
        }
        let sealed = crate::managed::verify_stage(&stage, &h)?;
        compiler(&stage, &h).context("SM83 compiler unavailable or changed. Run rgb setup")?;
        let mut gb = b.join("packager/bin/cargo-gb");
        if !managed || !executable(&gb) {
            if let Ok(p) = which("cargo-gb") {
                gb = p
            }
        }
        packager(&gb)?;
        let llvm = override_path("RGB_LLVM_BIN")
            .unwrap_or(stage.parent().context("invalid sysroot")?.join("llvm/bin"));
        let mut paths = vec![stage.join("bin"), gb.parent().unwrap().into()];
        paths.extend(env::split_paths(&env::var_os("PATH").unwrap_or_default()));
        Ok(Self {
            stage,
            sealed,
            gb,
            llvm,
            path: env::join_paths(paths)?,
        })
    }
    pub fn command(&self, bin: impl AsRef<std::ffi::OsStr>) -> Command {
        let mut c = Command::new(bin);
        c.env("PATH", &self.path)
            .env("RGB_LLVM_BIN", &self.llvm)
            .env_remove("RGB_INSPECT_BUILD")
            .env_remove("RUSTC")
            .env_remove("RUSTC_WRAPPER")
            .env_remove("RUSTC_WORKSPACE_WRAPPER");
        c
    }
    pub fn check_llvm(&self) -> Result<String> {
        for t in ["llvm-nm", "llvm-size"] {
            ensure!(
                executable(&self.llvm.join(t)),
                "missing {t} in {}",
                self.llvm.display()
            )
        }
        Ok(self.llvm.display().to_string())
    }
}
pub fn override_path(key: &str) -> Option<PathBuf> {
    env::var_os(key).filter(|s| !s.is_empty()).map(Into::into)
}
pub fn app() -> Result<PathBuf> {
    let b = managed::base()?;
    let a = override_path("RGB_POCKET_APP")
        .or_else(|| {
            [
                b.join("RGBPocket-v2.app"),
                b.join("RGBPocket.app"),
                home().ok()?.join("Applications/RGBPocket.app"),
                "/Applications/RGBPocket.app".into(),
            ]
            .into_iter()
            .find(|p| executable(&p.join("Contents/MacOS/RGBPocket")))
        })
        .context("run rgb setup or set RGB_POCKET_APP")?;
    ensure!(
        a.is_absolute() && executable(&a.join("Contents/MacOS/RGBPocket")),
        "invalid RGB_POCKET_APP"
    );
    Ok(a)
}
pub fn python() -> Result<PathBuf> {
    let p = managed::base()?.join("emulator/bin/python");
    Ok(override_path("RGB_EMULATOR_PYTHON").unwrap_or_else(|| {
        if executable(&p) {
            p
        } else {
            "python3".into()
        }
    }))
}
pub fn pyboy(root: &Path) -> Result<String> {
    let text = fs::read_to_string(root.join("tools/emulator-requirements.txt"))?;
    let (names, pins): (Vec<_>, Vec<_>) = text
        .lines()
        .filter_map(|s| s.split_whitespace().next()?.split_once("=="))
        .unzip();
    ensure!(
        names.first() == Some(&"pyboy") && lock().emulator["version"] == pins[0],
        "PyBoy pin mismatch"
    );
    let v=probe(Command::new(python()?).args(["-IB","-c","import pyboy, numpy, sdl2, sys; from importlib.metadata import version; print(*(version(n) for n in sys.argv[1:]))"]).args(names),30)?;
    ensure!(
        pins.join(" ") == v,
        "expected pinned PyBoy dependencies, got {v}"
    );
    Ok(v)
}
// Inspect paths only. A different entry can be a wrapper or a legacy install.
// Never execute a second CLI as a side effect of diagnosis.
pub fn path_matches(executable: &Path) -> bool {
    let Ok(actual) = executable.canonicalize() else {
        return false;
    };
    which("rgb").is_ok_and(|p| p.canonicalize().is_ok_and(|f| f == actual))
}
// Prefer the stable prefix/bin/rgb only while it selects this exact version.
// The paired Mac tools use a relative symlink, installed commands an absolute one.
fn managed_link(current: &Path) -> Option<PathBuf> {
    let version = current.parent()?.parent()?;
    let store = version.parent()?;
    if !store.ends_with("share/rgb")
        || !version.file_name()?.to_str()?.starts_with("cli-")
        || !current.ends_with("bin/rgb")
    {
        return None;
    }
    let link = store.parent()?.parent()?.join("bin/rgb");
    owned(link.parent()?, true).ok()?;
    (link.is_symlink() && link.canonicalize().ok()? == current).then_some(link)
}
pub fn show_cli_selection(path: &Path) {
    // A prefix can contain spaces, shell metacharacters and single quotes.
    let quoted = path.to_string_lossy().replace('\'', "'\\''");
    println!("To select this command for ./play and shell use, run");
    println!("  export RGB_CLI='{quoted}'");
}
pub fn doctor(root: &Path, required: bool, json: bool) -> Result<bool> {
    let current = env::current_exe()?.canonicalize()?;
    let path = which("rgb").ok();
    let matches = path_matches(&current);
    let cli = json!({"executable":current,"path":path,"path_matches":matches,
        "version":env!("CARGO_PKG_VERSION"),"rule_expectations":true});
    if !json {
        println!(
            "Native RGB {} · {}",
            env!("CARGO_PKG_VERSION"),
            current.display()
        );
        if !matches {
            if let Some(path) = path {
                println!(
                    "PATH selects {} first. This may be a wrapper or another version.",
                    path.display()
                );
            } else {
                println!("No rgb command on PATH.");
            }
            show_cli_selection(managed_link(&current).as_deref().unwrap_or(&current));
            println!("  \"$RGB_CLI\" doctor");
        }
    }
    let mut checks = json!({});
    let mut check = |key: &str, result: Result<String>, required: bool| {
        let ok = result.is_ok();
        let detail = result.unwrap_or_else(|e| format!("{e:#}"));
        if !json {
            println!(
                "{:8} {key:12} {detail}",
                if ok {
                    "OK"
                } else if required {
                    "MISSING"
                } else {
                    "OPTIONAL"
                }
            )
        }
        checks[key] = json!({"ok":ok,"required":required,"detail":detail});
    };
    for tool in ["cargo", "rustc"] {
        check(tool, version(tool), true)
    }
    let target = Target::discover();
    if let Ok(t) = &target {
        check("LLVM", t.check_llvm(), true);
        check(
            "Compiler tree",
            if t.sealed {
                Ok("full native receipt".into())
            } else {
                Err(anyhow::anyhow!("legacy or external toolchain. Target libraries lack a native integrity receipt"))
            },
            false,
        );
        check(
            "Cargo cache",
            (|| {
                for p in ["tools/rom", "examples/pressure-plate-rom"] {
                    probe(
                        t.command("cargo")
                            .current_dir(root)
                            .args([
                                "metadata",
                                "--locked",
                                "--offline",
                                "--format-version=1",
                                "--manifest-path",
                            ])
                            .arg(format!("{p}/Cargo.toml")),
                        30,
                    )?;
                }
                Ok("starter and ROM tools available offline".into())
            })(),
            true,
        );
    }
    check(
        "SM83",
        target.map(|t| format!("{} and {}", t.stage.display(), t.gb.display())),
        true,
    );
    if cfg!(target_os = "macos") {
        check(
            "RGB Pocket",
            (|| {
                let a = app()?;
                ensure!(
                    override_path("RGB_POCKET_APP").is_some()
                        || a != managed::base()?.join("RGBPocket.app"),
                    "run setup for dungeon saves"
                );
                Ok(a.display().to_string())
            })(),
            true,
        )
    }
    if cfg!(target_os = "linux") {
        check("SDL2 player", crate::player::available(), !required)
    }
    check(
        "PyBoy",
        managed::check(false).and_then(|_| {
            if !required
                && override_path("RGB_EMULATOR_PYTHON").is_none()
                && !executable(&managed::base()?.join("emulator/bin/python"))
            {
                anyhow::bail!("run rgb setup --pyboy for independent comparisons");
            }
            pyboy(root)
        }),
        required,
    );
    let ready = checks
        .as_object()
        .unwrap()
        .values()
        .all(|v| v["ok"] == true || v["required"] == false);
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({"ready":ready,"checks":checks,"cli":cli}))?
        )
    } else {
        println!(
            "{}",
            if ready {
                "Ready to build and play."
            } else {
                "Development setup incomplete. Run rgb setup."
            }
        )
    }
    Ok(ready)
}
