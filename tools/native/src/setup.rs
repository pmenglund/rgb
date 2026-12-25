// SPDX-License-Identifier: MIT
use crate::{common::*, managed, prebuilt, toolchain::*};
use anyhow::{ensure, Context, Result};
use std::{fs, path::Path, process::Command};

fn source(base: &Path, h: &str) -> Result<()> {
    let l = lock();
    let tmp = tempfile::tempdir_in(base)?;
    let src = tmp.path().join("rust-z80");
    for t in ["python3", "git", "cmake", "ninja", "cc", "c++"] {
        which(t)?;
    }
    run(Command::new("git").args(["init", "-q"]).arg(&src))?;
    let git = || {
        let mut c = Command::new("git");
        c.arg("-C").arg(&src);
        c
    };
    run(git().args(["fetch", "--depth=1", &l.rust.repository, &l.rust.commit]))?;
    run(git().args(["checkout", "--detach", &l.rust.commit]))?;
    run(git().args([
        "submodule",
        "update",
        "--init",
        "--depth=1",
        "src/llvm-project",
        "src/tools/cargo",
        "library/backtrace",
    ]))?;
    for (dir, rev) in [(".", &l.rust.commit), ("src/llvm-project", &l.llvm.commit)] {
        ensure!(
            probe(git().args(["-C", dir, "rev-parse", "HEAD"]), 30)? == *rev,
            "compiler revision mismatch"
        );
    }
    ensure!(
        fs::read_to_string(src.join("src/stage0"))?
            .lines()
            .any(|s| s
                == format!(
                    "compiler_git_commit_hash={}",
                    l.rust.stage0_commit.as_ref().unwrap()
                )),
        "wrong stage0"
    );
    ensure!(
        probe(
            git().args([
                "status",
                "--porcelain",
                "--untracked-files=all",
                "--ignore-submodules=none"
            ]),
            30
        )?
        .is_empty(),
        "dirty compiler checkout"
    );
    let config = tmp.path().join("bootstrap.toml");
    let backend = if h.starts_with("aarch64") {
        "AArch64"
    } else {
        "X86"
    };
    fs::write(
        &config,
        format!(
            r#"[llvm]
download-ci-llvm = false
targets = "{backend};Z80"
experimental-targets = "Z80"
link-jobs = 2
[rust]
deny-warnings = false
download-rustc = false
lld = true
channel = "nightly"
[build]
submodules = false
docs = false
locked-deps = true
extended = false
target = ["{h}", "sm83-nintendo-none-elf"]
[target.sm83-nintendo-none-elf]
optimized-compiler-builtins = false
rustflags = ["-Cllvm-args=-z80-warn-stack-align-padding=0"]
"#
        ),
    )?;
    run(Command::new("python3")
        .current_dir(&src)
        .args(["x.py", "build", "--config"])
        .arg(config)
        .args([
            "--stage",
            "1",
            "--jobs",
            &std::env::var("RGB_BUILD_JOBS").unwrap_or_else(|_| "4".into()),
            "--target",
            &format!("{h},{}", l.target),
            "library",
        ]))?;
    let stage = src.join("build").join(h).join("stage1");
    let mut files = vec!["bin/rustc".to_string()];
    for e in fs::read_dir(stage.join("lib"))? {
        let name = e?.file_name().into_string().ok().context("bad name")?;
        if name.starts_with("librustc_driver-") {
            files.push(format!("lib/{name}"))
        }
    }
    for n in ["gcc-ld/ld.lld", "rust-lld", "llvm-ar"] {
        files.push(format!("lib/rustlib/{h}/bin/{n}"))
    }
    let libs = format!("lib/rustlib/{}/lib", l.target);
    for entry in fs::read_dir(stage.join(&libs))? {
        let p = entry?.path();
        if p.is_file() {
            files.push(
                p.strip_prefix(&stage)?
                    .to_str()
                    .context("non-UTF8 target library")?
                    .to_owned(),
            )
        }
    }
    files.sort();
    let mut sums = String::new();
    for p in files {
        sums.push_str(&format!("{}  {p}\n", hash(&stage.join(&p))?))
    }
    fs::write(
        stage.join("rgb-toolchain.json"),
        serde_json::to_vec(
            &serde_json::json!({"rust":l.rust.commit,"llvm":l.llvm.commit,"checksums":sums}),
        )?,
    )?;
    compiler(&stage, h)?;
    publish(&src, &base.join("rust-z80"))
}
pub fn cargo_gb(root: &Path, dest: &Path, offline: bool) -> Result<()> {
    let gb = lock().rust_gb;
    let mut c = Command::new("cargo");
    c.current_dir(root)
        .args(["install", "--locked", "--root"])
        .arg(dest)
        .args(["--git", &gb.repository, "--rev", &gb.commit, "cargo-gb"]);
    if offline {
        c.arg("--offline");
    }
    run(&mut c)?;
    packager(&dest.join("bin/cargo-gb"))
}
fn fetch(root: &Path, dir: &str, offline: bool) -> Result<()> {
    let mut c = Command::new("cargo");
    c.current_dir(root)
        .args(["fetch", "--locked", "--manifest-path"])
        .arg(format!("{dir}/Cargo.toml"));
    if offline {
        c.arg("--offline");
    }
    run(&mut c)
}
pub fn setup(
    root: &Path,
    offline: bool,
    from_source: bool,
    py: bool,
    adopt: Option<&str>,
) -> Result<()> {
    managed::check(false)?;
    version("cargo")?;
    version("rustc")?;
    let h = host()?;
    // Child processes and all setup files inherit the legacy private mask.
    // Setup runs in the single-threaded CLI and exits after doctor.
    rustix::process::umask(rustix::fs::Mode::from_raw_mode(0o077));
    let b = managed::base()?;
    private(&b)?;
    let src = b.join("rust-z80");
    let stage = src.join("build").join(&h).join("stage1");
    let fresh = !stage.join("bin/rustc").is_file();
    if fresh {
        ensure!(
            !exists(&src)?,
            "inspect incomplete compiler installation first"
        );
        if from_source {
            ensure!(!offline, "source bootstrap needs network access");
            source(&b, &h)?
        } else {
            prebuilt::install(&b, &h, offline)?
        }
    }
    if fresh || adopt.is_some() || !home()?.join(".config/rgb/sm83.json").is_file() {
        managed::seal(&stage, &home()?.join(".config/rgb"), adopt, fresh)?;
    }
    let gb = b.join("packager");
    let bundle = root.join("bundle.json");
    if !gb.join("bin/cargo-gb").is_file() {
        ensure!(
            !exists(&gb)?,
            "inspect incomplete cargo-gb installation first"
        );
        let tmp = tempfile::tempdir_in(&b)?;
        let stage = tmp.path().join("packager");
        let info = if bundle.is_file() {
            Some(json_file(&bundle, 4194304)?)
        } else {
            None
        };
        if let Some(info) = info.filter(|i| i["host"] != "source") {
            ensure!(info["host"] == h, "wrong bundle host");
            fs::create_dir_all(stage.join("bin"))?;
            for n in ["bin/cargo-gb", ".crates2.json"] {
                let dest = stage.join(n);
                fs::copy(root.join(n), &dest)?;
                ensure!(info["files"][n] == hash(&dest)?, "bad packager checksum")
            }
            packager(&stage.join("bin/cargo-gb"))?;
        } else {
            cargo_gb(root, &stage, offline)?
        }
        publish(&stage, &gb)?;
    }
    Target::discover()?.check_llvm()?;
    for d in ["tools/rom", "examples/pressure-plate-rom"] {
        fetch(root, d, offline)?
    }
    if !bundle.is_file() {
        for d in [
            "examples/demo-rom",
            "examples/lost-raven-rom",
            "examples/boot-rom",
        ] {
            fetch(root, d, offline)?
        }
    }
    let v = b.join("emulator");
    let marker = v.join(".rgb-installing");
    if py
        && override_path("RGB_EMULATOR_PYTHON").is_none()
        && (!v.join("bin/python").is_file() || exists(&marker)?)
    {
        ensure!(!offline, "PyBoy installation requires network access");
        if exists(&marker)? {
            owned(&marker, false)?
        } else {
            fs::create_dir(&v)?;
            fs::File::create_new(&marker)?;
        }
        run(Command::new("python3.13").args(["-m", "venv"]).arg(&v))?;
        run(Command::new(v.join("bin/python")).current_dir(root).args([
            "-m",
            "pip",
            "install",
            "--require-hashes",
            "--only-binary=:all:",
            "-r",
            "tools/emulator-requirements.txt",
        ]))?;
        pyboy(root)?;
        fs::remove_file(marker)?;
    }
    if cfg!(target_os = "macos")
        && override_path("RGB_POCKET_APP").is_none()
        && app().map_or(true, |p| p == b.join("RGBPocket.app"))
    {
        fetch(root, "pocket", offline)?;
        let temp = tempfile::tempdir_in(&b)?;
        let derived = temp.path().join("DerivedData");
        let mut c = Command::new("xcodebuild");
        if offline {
            c.env("CARGO_NET_OFFLINE", "true");
        }
        run(c
            .current_dir(root)
            .args([
                "-quiet",
                "-project",
                "apps/RGBPocket/RGBPocket.xcodeproj",
                "-scheme",
                "RGBPocket",
                "-configuration",
                "Release",
                "-destination",
                "platform=macOS,arch=arm64",
                "-derivedDataPath",
            ])
            .arg(&derived)
            .args(["CODE_SIGNING_ALLOWED=NO", "build"]))?;
        publish(
            &derived.join("Build/Products/Release/RGBPocket.app"),
            &b.join("RGBPocket-v2.app"),
        )?;
        managed::pocket(&b, &home()?.join(".config/rgb"), true)?;
    }
    Ok(())
}
