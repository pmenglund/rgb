// SPDX-License-Identifier: MIT
//! Exercise the production binary. Never select a hardware action.
use anyhow::{Context, Result};
use serde_json::Value;
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    path::Path,
    process::{Child, Command, Stdio},
    time::Duration,
};
const RGB: &str = env!("CARGO_BIN_EXE_rgb");
struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn project(path: &Path, template: &str) -> Result<()> {
    assert!(Command::new(RGB)
        .args(["new", "--template", template])
        .arg(path)
        .status()?
        .success());
    Ok(())
}
#[test]
fn relay_rules_is_an_opt_in_overlay() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let plain = tmp.path().join("plain");
    let rules = tmp.path().join("rules");
    project(&plain, "relay")?;
    project(&rules, "relay-rules")?;
    for file in [
        "assets/studio.json",
        "src/game.rs",
        "src/lib.rs",
        "tests/route.json",
        "tests/golden/keeper.png",
    ] {
        assert_eq!(
            fs::read(plain.join(file))?,
            fs::read(rules.join(file))?,
            "{file}"
        );
    }
    assert!(!plain.join("src/rules.rs").exists());
    assert_eq!(
        fs::read_to_string(rules.join("host/.gitignore"))?,
        "/target/\n"
    );
    for file in [
        "src/rules.rs",
        "src/interaction.rs",
        "crates/rgb-game/src/rules.rs",
        "crates/rgb-game/src/camera.rs",
        "crates/rgb-game/src/metasprite.rs",
        "tools/rom/src/metasprite.rs",
        "host/Cargo.toml",
        "host/Cargo.lock",
        "host/quest.rs",
        "host/dock.patch",
        "lens.patch",
    ] {
        assert!(rules.join(file).is_file(), "{file}");
    }
    Ok(())
}

#[test]
fn cartridge_guards() -> Result<()> {
    let d = tempfile::tempdir()?;
    let root = d.path();
    let mut image = vec![0; 32768];
    image[0x14d] = rgb_rom::header_sum(&image);
    let sum = rgb_rom::global_sum(&image);
    image[0x14e..0x150].copy_from_slice(&sum);
    fs::write(root.join("game.gb"), &image)?;
    fs::write(root.join("save.sav"), [0; 32768])?;
    let rgb = |args: &[&str]| {
        Command::new(RGB)
            .current_dir(root)
            .args(args)
            .stdin(Stdio::null())
            .env("PATH", "")
            .output()
    };
    for args in [
        &["load", "game.gb", "--dry-run"][..],
        &["flash", "game.gb"],
        &["restore-save", "save.sav", "--rom", "game.gb"],
    ] {
        let o = rgb(args)?;
        assert!(o.status.success());
        assert!(String::from_utf8(o.stdout)?.contains(&rgb_rom::digest(&image)))
    }
    for args in [
        &["load", "game.gb"][..],
        &["flash", "game.gb", "--no-backup"],
        &[
            "restore-save",
            "save.sav",
            "--rom",
            "game.gb",
            "--apply",
            "wrong",
            "--backup",
            "new",
        ],
        &["flash", "game.gb", "--apply", &rgb_rom::digest(&image)],
        &[
            "load",
            "game.gb",
            "--no-backup",
            "--backup",
            "new",
            "--dry-run",
        ],
    ] {
        let o = rgb(args)?;
        assert!(!o.status.success());
        assert!(!String::from_utf8(o.stderr)?.contains("openFPGALoader"))
    }
    assert!(!root.join("new").exists());
    Ok(())
}
#[test]
fn loopback_editor() -> Result<()> {
    editor_case("dungeon", "rooms")
}
#[test]
fn loopback_studio() -> Result<()> {
    editor_case("relay", "world")
}
fn editor_case(template: &str, endpoint: &str) -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let game = tmp.path().join("game");
    project(&game, template)?;
    let mut p = Running(
        Command::new(RGB)
            .current_dir(&game)
            .args(["edit", "--no-open"])
            .stdout(Stdio::piped())
            .spawn()?,
    );
    let mut lines = BufReader::new(p.0.stdout.take().unwrap()).lines();
    let url = lines.next().context("no editor URL")??;
    let (host, key) = url
        .strip_prefix("http://127.0.0.1:")
        .context("unexpected bind address")?
        .split_once("/#")
        .unwrap();
    let host = format!("127.0.0.1:{host}");
    let request = |h: &str,
                   k: &str,
                   origin: &str,
                   body: Option<&str>,
                   extra: &str|
     -> Result<(u16, Value)> {
        let mut s = TcpStream::connect(&host)?;
        s.set_read_timeout(Some(Duration::from_secs(6)))?;
        let method = if body.is_some() { "POST" } else { "GET" };
        let data = body.unwrap_or("");
        write!(s,"{method} /{endpoint} HTTP/1.1\r\nHost: {h}\r\nOrigin: http://{origin}\r\nX-RGB: {k}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{extra}\r\n{data}",data.len())?;
        let mut reply = String::new();
        s.read_to_string(&mut reply)?;
        let (hdr, json) = reply.split_once("\r\n\r\n").context("invalid response")?;
        assert!(hdr.contains("frame-ancestors 'none'") && hdr.contains("Cache-Control: no-store"));
        Ok((hdr[9..12].parse()?, serde_json::from_str(json)?))
    };
    assert_eq!(request("localhost", key, &host, None, "")?.0, 403);
    assert_eq!(request(&host, "wrong", &host, None, "")?.0, 403);
    assert_eq!(request(&host, key, "wrong", Some("{}"), "")?.0, 403);
    for extra in [
        "Content-Length: 2\r\n",
        "Transfer-Encoding: chunked\r\n",
        "Host: bad\r\n",
    ] {
        assert_eq!(request(&host, key, &host, Some("{}"), extra)?.0, 400)
    }
    let (status, data) = request(&host, key, &host, None, "")?;
    assert_eq!(status, 200);
    if endpoint == "world" {
        let mut doc = data;
        assert_eq!(doc["world"]["rooms"].as_array().unwrap().len(), 10);
        let post = |d: &Value| request(&host, key, &host, Some(&d.to_string()), "");
        doc["world"]["rooms"][0]["spawn"] = serde_json::json!([0, 0]);
        assert_eq!(post(&doc)?.0, 400);
        doc["world"]["rooms"][0]["spawn"] = serde_json::json!([4, 9]);
        assert_eq!(post(&doc)?.0, 200);
        assert_eq!(post(&doc)?.0, 409);
        let mut next = request(&host, key, &host, None, "")?.1;
        next["world"]["rooms"][0]["id"] = 10.into();
        next["world"]["next_id"] = 11.into();
        assert_eq!(post(&next)?.0, 200);
        let mut reuse = request(&host, key, &host, None, "")?.1;
        reuse["world"]["rooms"][0]["id"] = 0.into();
        assert_eq!(post(&reuse)?.0, 400);
        doc = next;
        let file = game.join("assets/studio.json");
        let saved: Value = serde_json::from_slice(&fs::read(&file)?)?;
        assert_eq!(saved, doc["world"]);
        // The server may already be running when an external edit upgrades the project.
        let linked = tmp.path().join("linked");
        project(&linked, "objects")?;
        let bytes = fs::read(linked.join("assets/studio.json"))?;
        let rejected = Command::new(RGB)
            .current_dir(&linked)
            .args(["edit", "--no-open"])
            .output()?;
        assert!(
            !rejected.status.success()
                && String::from_utf8_lossy(&rejected.stderr).contains("RGB Studio")
        );
        let mut attempt = request(&host, key, &host, None, "")?.1;
        attempt["world"] = serde_json::from_slice(&bytes)?;
        assert_eq!(post(&attempt)?.0, 400);
        assert_eq!(serde_json::from_slice::<Value>(&fs::read(&file)?)?, saved);
        fs::write(&file, &bytes)?;
        assert_eq!(request(&host, key, &host, None, "")?.0, 400);
        doc["revision"] = rgb_rom::digest(&bytes).into();
        assert_eq!(post(&doc)?.0, 400);
        assert_eq!(fs::read(&file)?, bytes);
        fs::rename(&file, game.join("backup"))?;
        std::os::unix::fs::symlink("../backup", file)?;
        assert_eq!(request(&host, key, &host, None, "")?.0, 400);
        return Ok(());
    }
    assert_eq!(data["rooms"].as_array().unwrap().len(), 3);
    let art = serde_json::json!({"sheet":"sprites.png","tile":1,"pixels":"3".repeat(64),
        "revision":data["art"]["sprites.png"]});
    let paint = |d: &Value| request(&host, key, &host, Some(&d.to_string()), "");
    let original = fs::read(game.join("assets/sprites.png"))?;
    assert_eq!(paint(&art)?.0, 200);
    assert_eq!(paint(&art)?.0, 409);
    let now = fs::read(game.join("assets/sprites.png"))?;
    let before = rgb_rom::pixels(&original, 64, 8).unwrap();
    let after = rgb_rom::pixels(&now, 64, 8).unwrap();
    for i in 0..512 {
        let pixel = i * 3..i * 3 + 3;
        assert_eq!(
            &after[pixel.clone()],
            if i % 64 / 8 == 1 {
                &[0; 3]
            } else {
                &before[pixel]
            }
        );
    }
    let mut doc = data["rooms"][0].clone();
    doc["room"]["objects"]["hero"][0] = 8.into();
    let post = |d: &Value| request(&host, key, &host, Some(&d.to_string()), "");
    assert_eq!(post(&doc)?.0, 200);
    assert_eq!(post(&doc)?.0, 409);
    doc["room"]["objects"]["hero"][0] = 0.into();
    assert_eq!(post(&doc)?.0, 400);
    let saved: Value = serde_json::from_slice(&fs::read(game.join("assets/rooms/hall.json"))?)?;
    assert_eq!(saved["objects"]["hero"][0], 8);
    Ok(())
}
#[test]
fn studio_version_is_available_outside_a_game() -> Result<()> {
    let d = tempfile::tempdir()?;
    let out = Command::new(RGB)
        .current_dir(d.path())
        .arg("studio-world-version")
        .output()?;
    assert!(out.status.success());
    assert_eq!(out.stdout, b"3\n");
    assert!(fs::read_dir(d.path())?.next().is_none());
    Ok(())
}
#[test]
fn bundle_checks() -> Result<()> {
    let d = tempfile::tempdir()?;
    let root = d.path();
    let mut outputs = vec![];
    for n in ["one", "two"] {
        let out = root.join(n);
        let args = || {
            Command::new(RGB)
                .args(["package", "--source"])
                .arg(&out)
                .output()
        };
        assert!(args()?.status.success());
        assert!(!args()?.status.success());
        outputs.push(fs::read(out.join("rgb-source.tar.gz"))?);
    }
    assert_eq!(outputs[0], outputs[1]);
    let mut ar = tar::Archive::new(flate2::read::GzDecoder::new(&outputs[0][..]));
    ar.unpack(root)?;
    assert_eq!(
        fs::read(root.join("rgb/README.md"))?,
        fs::read(root.join("rgb/docs/SOURCE_INSTALL.md"))?
    );
    for excluded in [
        "install.py",
        "bin",
        "tools/chromatic/cli.py",
        "tools/development.py",
    ] {
        assert!(!root.join("rgb").join(excluded).exists());
    }
    let path = root.join("rgb/bin");
    fs::create_dir(&path)?;
    // Keep the writable descriptor out of this multithreaded test process.
    // A sibling test forking during fs::copy can inherit it until exec and
    // make the very next launch of the copied CLI fail with ETXTBSY on Linux.
    assert!(Command::new("cp")
        .arg(RGB)
        .arg(path.join("rgb"))
        .status()?
        .success());
    let install = |name: &str| {
        Command::new(path.join("rgb"))
            .args(["install", "--prefix"])
            .arg(root.join(name))
            .output()
    };
    assert!(install("prefix")?.status.success());
    assert!(!install("prefix")?.status.success());
    let unusual = "user's RGB $(not-a-command)";
    let result = install(unusual)?;
    assert!(result.status.success());
    let advice = String::from_utf8(result.stdout)?;
    let selection = |advice: &str| -> Result<std::path::PathBuf> {
        let export = advice
            .lines()
            .find(|s| s.trim_start().starts_with("export RGB_CLI="))
            .context("missing exact CLI selection")?;
        let selected = Command::new("sh")
            .args(["-c", &format!("{export}\nprintf %s \"$RGB_CLI\"")])
            .output()?;
        assert!(selected.status.success() && selected.stderr.is_empty());
        Ok(String::from_utf8(selected.stdout)?.into())
    };
    assert!(advice.contains("\"$RGB_CLI\" setup\n  \"$RGB_CLI\" doctor"));
    assert_eq!(selection(&advice)?, root.join(unusual).join("bin/rgb"));
    let cli = root.join("prefix/bin/rgb");
    assert!(Command::new(&cli)
        .arg("new")
        .arg(root.join("test-game"))
        .status()?
        .success());
    // Recreate the versioned link used by the Python installer.
    use std::os::unix::fs::{symlink, PermissionsExt};
    let prefix = root.join("home/.local");
    let link = prefix.join("bin/rgb");
    let upgrade = || {
        Command::new(path.join("rgb"))
            .args(["install", "--upgrade", "--prefix"])
            .arg(&prefix)
            .output()
    };
    fs::create_dir_all(link.parent().unwrap())?;
    fs::write(&link, "keep")?;
    assert!(!upgrade()?.status.success());
    assert_eq!(fs::read(&link)?, b"keep");
    fs::remove_file(&link)?;
    symlink(&cli, &link)?;
    assert!(!upgrade()?.status.success());
    assert_eq!(fs::read_link(&link)?, cli);
    fs::remove_file(&link)?;
    let launcher = b"#!/bin/sh\nexit 42\n";
    let info = serde_json::to_vec(&serde_json::json!({
        "host": "source", "files":{"tools/rgb":rgb_rom::digest(launcher)}
    }))?;
    let old = prefix.join(format!("share/rgb/cli-{}", &rgb_rom::digest(&info)[..16]));
    fs::create_dir_all(old.join("tools"))?;
    let legacy = old.join("tools/rgb");
    fs::write(&legacy, "changed")?;
    fs::set_permissions(&legacy, fs::Permissions::from_mode(0o700))?;
    fs::write(old.join("bundle.json"), &info)?;
    symlink(&legacy, &link)?;
    assert!(!install("home/.local")?.status.success());
    assert!(!upgrade()?.status.success());
    assert_eq!(fs::read_link(&link)?, legacy);
    fs::write(&legacy, launcher)?;
    let input = root.join("rgb/tools/editor.js");
    let original = fs::read(&input)?;
    fs::write(&input, "bad")?;
    assert!(!upgrade()?.status.success());
    assert_eq!(fs::read_link(&link)?, legacy);
    fs::write(&input, original)?;
    let result = upgrade()?;
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(fs::read(&legacy)?, launcher);
    let first = fs::read_link(&link)?;
    assert!(first.ends_with("bin/rgb"));
    let advise = |exe: &Path| -> Result<_> {
        let output = Command::new(exe)
            .env("HOME", root.join("home"))
            .env("PATH", "")
            .arg("doctor")
            .output()?;
        selection(&String::from_utf8(output.stdout)?)
    };
    let selected = advise(&link)?;
    assert_eq!(selected, prefix.canonicalize()?.join("bin/rgb"));
    assert_eq!(selected.canonicalize()?, first.canonicalize()?);
    assert!(!upgrade()?.status.success());
    // Simulate a second source version, then launch the original project
    // through the default prefix without adding anything to PATH.
    let receipt = root.join("rgb/bundle.json");
    let mut bytes = fs::read(&receipt)?;
    bytes.push(b'\n');
    fs::write(receipt, bytes)?;
    assert!(upgrade()?.status.success());
    assert_ne!(fs::read_link(&link)?, first);
    assert!(first.is_file());
    assert_eq!(selected.canonicalize()?, link.canonicalize()?);
    assert_eq!(advise(&first)?, first.canonicalize()?);
    let play = Command::new(root.join("test-game/play"))
        .env("PATH", "")
        .env_remove("RGB_CLI")
        .env("HOME", root.join("home"))
        .arg("--help")
        .output()?;
    assert!(play.status.success() && String::from_utf8(play.stdout)?.contains("--compare"));
    fs::write(root.join("rgb/tools/editor.js"), "modified")?;
    assert!(String::from_utf8(install("second")?.stderr)?.contains("checksum mismatch"));
    assert!(!root.join("second/bin/rgb").exists());
    Ok(())
}

fn wait_for(mut ready: impl FnMut() -> bool) -> Result<()> {
    for _ in 0..200 {
        if ready() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    anyhow::bail!("timed out waiting for player")
}
fn terminate(child: &mut Child) -> Result<()> {
    use rustix::process::{kill_process, Pid, Signal};
    use wait_timeout::ChildExt;
    kill_process(Pid::from_raw(child.id() as i32).unwrap(), Signal::TERM)?;
    assert!(child
        .wait_timeout(Duration::from_secs(5))?
        .context("player did not exit")?
        .success());
    Ok(())
}

fn fixture_rom() -> Vec<u8> {
    // Jump beyond the header, write one RAM transaction, publish a single
    // inspection slot and spin. No boot ROM or proprietary input is used.
    let mut data = vec![0; 32768];
    data[0x100..0x103].copy_from_slice(&[0xc3, 0x50, 1]);
    data[0x147..0x14a].copy_from_slice(&[0x1b, 0, 2]);
    let code = [
        0x3e, 10, 0xea, 0, 0, 0x3e, 42, 0xea, 0, 0xa0, 0xaf, 0xea, 0, 0, 0x3e, 42, 0xea, 1, 0xc0,
        0x3e, 0xa0, 0xea, 0, 0xc0, 0x18, 0xfe,
    ];
    data[0x150..0x150 + code.len()].copy_from_slice(&code);
    data[0x14d] = rgb_rom::header_sum(&data);
    let sum = rgb_rom::global_sum(&data);
    data[0x14e..0x150].copy_from_slice(&sum);
    data
}
#[test]
fn sdl_dummy_battery_and_inspection() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let data = fixture_rom();
    fs::write(dir.join("fixture.gb"), &data)?;
    let screen = dir.join("target/rgb-emulator/screen.png");
    let ram = dir.join("fixture.gb.ram");
    for inspect in [true, false] {
        let descriptor = dir.join("fixture.inspect.json");
        if inspect {
            fs::write(&descriptor,serde_json::json!({"version":1,"rom_sha256":rgb_rom::digest(&data),"address":49152,"slot_size":1,"fields":[{"name":"answer","type":"u8","offset":0}]}).to_string())?;
        } else {
            fs::remove_file(descriptor)?
        }
        let mut p = Running(
            Command::new(RGB)
                .args(["player", "fixture.gb"])
                .current_dir(dir)
                .env("SDL_VIDEODRIVER", "dummy")
                .env("SDL_AUDIODRIVER", "dummy")
                .spawn()?,
        );
        wait_for(|| screen.is_file() && (inspect || ram.is_file()))?;
        let bytes = fs::read(&screen)?;
        assert_eq!(bytes.windows(11).any(|w| w == b"\"answer\":42"), inspect);
        terminate(&mut p.0)?;
        assert!(!screen.exists());
        assert_eq!(ram.exists(), !inspect);
    }
    let save = fs::read(ram)?;
    assert_eq!(save.len(), 8192);
    assert_eq!(save[0], 42);
    assert!(save[1..].iter().all(|b| *b == 255));
    Ok(())
}

fn toolchain(root: &Path) -> Result<Command> {
    let home = root.join("home");
    let bin = root.join("bin");
    let game = root.join("game");
    project(&game, "blank")?;
    fs::create_dir(&bin)?;
    let fake = bin.join("rustc");
    assert!(Command::new("rustc")
        .arg("--edition=2021")
        .arg("tests/support/fake.rs")
        .arg("-o")
        .arg(&fake)
        .status()?
        .success());
    let pins: Value = serde_json::from_slice(&fs::read(game.join("reference/rust-target.json"))?)?;
    let host = "x86_64-unknown-linux-gnu";
    let base = home.join(".local/share/rgb/sm83");
    let build = base.join("rust-z80/build").join(host);
    let stage = build.join("stage1");
    let gb = base.join("packager");
    let config = home.join(".config/rgb");
    let libs = stage.join("lib/rustlib/sm83-nintendo-none-elf/lib");
    for dir in [
        &config,
        &libs,
        &gb.join("bin"),
        &build.join("llvm/bin"),
        &stage.join("bin"),
        &stage.join(format!("lib/rustlib/{host}/bin/gcc-ld")),
    ] {
        fs::create_dir_all(dir)?
    }
    let mut checksums = String::new();
    let sha = rgb_rom::digest(&fs::read(&fake)?);
    for file in [
        "bin/rustc",
        "lib/librustc_driver-test",
        &format!("lib/rustlib/{host}/bin/gcc-ld/ld.lld"),
        &format!("lib/rustlib/{host}/bin/rust-lld"),
        &format!("lib/rustlib/{host}/bin/llvm-ar"),
    ] {
        fs::hard_link(&fake, stage.join(file))?;
        checksums.push_str(&format!("{sha}  {file}\n"));
    }
    let manifest=serde_json::json!({"rust":pins["rust"]["commit"],"llvm":pins["llvm"]["commit"],"checksums":checksums}).to_string();
    fs::write(stage.join("rgb-toolchain.json"), &manifest)?;
    fs::write(config.join("sm83.json"),serde_json::json!({
        format!("rust-z80/build/{host}/stage1/bin/rustc"):sha,
        format!("rust-z80/build/{host}/stage1/rgb-toolchain.json"):rgb_rom::digest(manifest.as_bytes())
    }).to_string())?;
    let record = format!(
        "cargo-gb test (git+test#{})",
        pins["rust_gb"]["commit"].as_str().unwrap()
    );
    fs::write(
        gb.join(".crates2.json"),
        serde_json::json!({"installs":{record:{"bins":["cargo-gb"]}}}).to_string(),
    )?;
    fs::write(libs.join("libcore-test.rlib"), "")?;
    for path in [
        gb.join("bin/cargo-gb"),
        bin.join("python"),
        bin.join("cargo"),
        build.join("llvm/bin/llvm-size"),
        build.join("llvm/bin/llvm-nm"),
    ] {
        fs::hard_link(&fake, path)?;
    }
    let mut cmd = Command::new(RGB);
    cmd.current_dir(&game)
        .env("PATH", &bin)
        .env("HOME", &home)
        .env("RGB_EMULATOR_PYTHON", bin.join("python"))
        .env_remove("RGB_LLVM_BIN")
        .env("TEST_PIN", pins["rust"]["commit"].as_str().unwrap());
    Ok(cmd)
}

#[test]
fn platform_player_and_pyboy_override() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().canonicalize()?;
    let mut cmd = toolchain(&root)?;
    let game = root.join("game");
    fs::write(game.join("src/a"), "ok")?;
    let app = root.join("Test Pocket.app");
    fs::create_dir_all(app.join("Contents/MacOS"))?;
    for dest in [root.join("bin/open"), app.join("Contents/MacOS/RGBPocket")] {
        fs::hard_link(root.join("bin/rustc"), dest)?;
    }
    cmd.arg("play")
        .env("TEST_LAUNCH", "1")
        .env("RGB_POCKET_APP", &app)
        .env_remove("RGB_LINUX_PLAYER");
    let rom = game.join("target/test.gb");
    let pyboy = format!("-B\ntools/rgb_screen.py\n{}", rom.display());
    let args = game.join("player-args");
    assert!(cmd.status()?.success());
    let expected = if cfg!(target_os = "macos") {
        format!("-n\n{}\n--args\n--rom\n{}", app.display(), rom.display())
    } else {
        pyboy.clone()
    };
    assert_eq!(fs::read_to_string(&args)?, expected);
    fs::remove_file(&args)?;
    assert!(cmd
        .arg("--pyboy")
        .env("RGB_LINUX_PLAYER", "sdl")
        .status()?
        .success());
    assert_eq!(fs::read_to_string(&args)?, pyboy);
    Ok(())
}

#[test]
fn native_studio_commands() -> Result<()> {
    use serde_json::json;
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().canonicalize()?;
    let cmd = toolchain(&root)?;
    let game = root.join("game");
    fs::write(game.join("src/a"), "fixture")?;
    let target = game.join("target");
    fs::create_dir_all(&target)?;
    let rom = fixture_rom();
    fs::write(target.join("test.gb"), &rom)?;
    fs::write(target.join("test.inspect.json"),json!({"version":1,"rom_sha256":rgb_rom::digest(&rom),"address":49152,"slot_size":1,"fields":[{"name":"answer","type":"u8","offset":0}]}).to_string())?;
    let mut elf = [0u8; 132];
    elf[..6].copy_from_slice(b"\x7fELF\x01\x01");
    elf[32] = 52;
    elf[46] = 40;
    elf[48] = 2;
    elf[60] = 2;
    elf[65] = 1;
    elf[72] = 32;
    elf[100] = 2;
    elf[105] = 0xc0;
    elf[112] = 3;
    fs::write(target.join("test.elf"), elf)?;
    let run = |args: &[&str]| {
        let mut c = Command::new(RGB);
        c.current_dir(&game).args(args);
        for (k, v) in cmd.get_envs() {
            if let Some(v) = v {
                c.env(k, v);
            } else {
                c.env_remove(k);
            }
        }
        c
    };
    let stats = run(&["stats", "--frames", "4", "--json"]).output()?;
    assert!(
        stats.status.success(),
        "{}",
        String::from_utf8_lossy(&stats.stderr)
    );
    let info: Value = serde_json::from_slice(&stats.stdout)?;
    assert_eq!(
        (
            info["frames"].as_u64(),
            info["rom"].as_u64(),
            info["static_wram"].as_u64()
        ),
        (Some(4), Some(288), Some(3))
    );
    let script = "tests/profile.json";
    fs::write(
        game.join(script),
        r#"[{"frames":4,"expect":{"answer":42}}]"#,
    )?;
    let profile = run(&["stats", "--scenario", script, "--json"]).output()?;
    assert!(
        profile.status.success(),
        "{}",
        String::from_utf8_lossy(&profile.stderr)
    );
    let result: Value = serde_json::from_slice(&profile.stdout)?;
    assert_eq!(result["frames"], 4);
    assert_eq!(result["static_wram"], 3);
    fs::write(game.join("budgets.json"), r#"{"static_wram":2}"#)?;
    let failure = run(&["test", script]).output()?;
    assert!(!failure.status.success());
    assert!(String::from_utf8_lossy(&failure.stderr).contains("static_wram 3 exceeds 2"));
    assert_eq!(
        result,
        serde_json::from_slice::<Value>(&fs::read(game.join("target/tests/profile/stats.json"))?)?
    );
    fs::write(game.join("budgets.json"), r#"{"static_wram":3}"#)?;
    assert!(run(&["test", script]).output()?.status.success());
    for args in [&["debug"][..], &["record", "trip"], &["record", "busy"]] {
        let mut p = Running(run(args).arg("--no-open").stdout(Stdio::piped()).spawn()?);
        let url = BufReader::new(p.0.stdout.take().unwrap())
            .lines()
            .next()
            .context("no player URL")??;
        let (host, key) = url
            .strip_prefix("http://")
            .context("invalid URL")?
            .split_once("/#")
            .unwrap();
        let send = |q: Value, status: u16| -> Result<Value> {
            let mut stream = TcpStream::connect(host)?;
            stream.set_read_timeout(Some(Duration::from_secs(8)))?;
            let data = q.to_string();
            write!(stream,"POST /frame HTTP/1.1\r\nHost: {host}\r\nOrigin: http://{host}\r\nX-RGB: {key}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{data}",data.len())?;
            let mut reply = String::new();
            stream.read_to_string(&mut reply)?;
            let (hdr, json) = reply.split_once("\r\n\r\n").context("invalid response")?;
            assert_eq!(hdr[9..12].parse::<u16>()?, status, "{json}");
            Ok(serde_json::from_str(json)?)
        };
        if args[0] == "debug" {
            let result = send(
                json!({"frames":10,"field":"answer","value":42,"address":49152}),
                200,
            )?;
            assert_eq!(result["memory"][1], 42);
            assert_eq!(result["advanced"], 1);
            assert_eq!(result["stopped"], true);
            continue;
        }
        send(json!({"frames":3}), 200)?;
        send(json!({"action":"mark"}), 200)?;
        send(json!({"frames":4,"mask":1}), 200)?;
        let tests = game.join("tests");
        if args[1] == "busy" {
            fs::write(tests.join("golden/busy-7.png"), b"keep")?;
            send(json!({"action":"save"}), 409)?;
            assert_eq!(fs::read(tests.join("golden/busy-7.png"))?, b"keep");
            assert!(!tests.join("busy.json").exists() && !tests.join("golden/busy-3.png").exists());
        } else {
            assert_eq!(
                send(json!({"action":"save"}), 200)?,
                json!({"saved":true,"checkpoints":2})
            );
            let route: Value = serde_json::from_slice(&fs::read(tests.join("trip.json"))?)?;
            assert_eq!(route[1]["buttons"], json!(["right"]));
            assert_eq!(route[1]["expect"]["answer"], 42);
            for n in [3, 7] {
                assert!(
                    fs::read(tests.join(format!("golden/trip-{n}.png")))?.starts_with(b"\x89PNG")
                );
            }
        }
    }
    Ok(())
}

#[test]
fn watcher_retains_and_reaps_players() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().canonicalize()?;
    let mut cmd = toolchain(&root)?;
    let game = root.join("game");
    let edit = game.join("src/a");
    fs::write(&edit, "ok")?;
    let mut watcher = Running(cmd.args(["dev", "--pyboy"]).spawn()?);
    let pid = || {
        fs::read_to_string(game.join("running"))
            .ok()?
            .parse::<i32>()
            .ok()
            .and_then(rustix::process::Pid::from_raw)
    };
    let alive = |id| rustix::process::test_kill_process(id).is_ok();
    wait_for(|| pid().is_some())?;
    let first = pid().unwrap();
    fs::write(&edit, "bad")?;
    wait_for(|| game.join("failed").exists())?;
    assert!(alive(first));
    fs::write(&edit, "fixed")?;
    wait_for(|| pid().is_some_and(|id| id != first))?;
    let second = pid().unwrap();
    assert!(!alive(first));
    fs::write(game.join("quit"), "")?;
    wait_for(|| !alive(second))?;
    fs::remove_file(game.join("quit"))?;
    fs::write(edit, "restart")?;
    wait_for(|| pid().is_some_and(|id| id != second))?;
    let last = pid().unwrap();
    terminate(&mut watcher.0)?;
    assert!(!alive(last));
    Ok(())
}

#[test]
fn rules_check_uses_live_inputs_and_reports_the_first_mismatch() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let game = temp.path().join("test game");
    project(&game, "relay-rules")?;
    let check = |args: &[&str]| Command::new(RGB).current_dir(&game).args(args).output();
    let json = ["test", "--rules", "--json"];
    // This works without generated assets or a project-owned host harness.
    fs::rename(game.join("host"), temp.path().join("original-host"))?;
    let first = check(&json)?;
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let report: Value = serde_json::from_slice(&first.stdout)?;
    assert_eq!(report["passed"], true);
    assert_eq!(report["doors"], 18);
    assert_eq!(report["checks"], 9216);
    let world = game.join("assets/studio.json");
    let mut moved: Value = serde_json::from_slice(&fs::read(&world)?)?;
    moved["rooms"].as_array_mut().unwrap().swap(0, 4);
    let bytes = serde_json::to_vec(&moved)?;
    fs::write(&world, &bytes)?;
    let input = game.join("src/interaction.rs");
    let original = fs::read_to_string(&input)?;
    // Open only on the drawing path when Dock's placement would ordinarily deny entry.
    let faulty = original.replace("pub(super) fn powered(&self, obj: &[u8; 10]) -> bool {",
        "pub(super) fn powered(&self, obj: &[u8; 10]) -> bool { if self.save_id() == 0 { return true; }");
    assert_ne!(original, faulty);
    fs::write(&input, &faulty)?;
    let bad = check(&json)?;
    assert_eq!(bad.status.code(), Some(1));
    let problem: Value = serde_json::from_slice(&bad.stdout)?;
    assert_eq!(problem["passed"], false);
    for (key, n) in [
        ("room", 0),
        ("target", 1),
        ("slot", 4),
        ("x", 17),
        ("y", 9),
        ("power", 0),
        ("tile", 9),
        ("clock", 1),
    ] {
        assert_eq!(problem["door"][key], n, "{key}");
    }
    assert_eq!(problem["door"]["cleared"], false);
    assert!(problem["message"]
        .as_str()
        .unwrap()
        .contains("Dock → Intake"));
    assert_eq!(fs::read(&world)?, bytes);
    assert_eq!(fs::read_to_string(&input)?, faulty);
    assert!(!game.join("assets/objects.bin").exists());
    assert!(!game.join("target").exists());
    // A stricter drawing predicate can agree on every authored state, then
    // diverge as soon as the saved requirement is removed in memory.
    let masked = faulty.replace("return true;", "if obj[4] == 0 { return false; }");
    fs::write(&input, masked)?;
    let neutral = check(&json)?;
    assert_eq!(neutral.status.code(), Some(1));
    let report: Value = serde_json::from_slice(&neutral.stdout)?;
    assert_eq!(report["door"]["cleared"], true);
    assert_eq!(report["door"]["tile"], 8);
    assert_eq!(report["door"]["after"], 1);
    assert_eq!(report["door"]["clock"], 0);
    assert_eq!(fs::read(&world)?, bytes);
    let wrong_room = original.replace(
        "self.enter(dest.0)",
        "self.enter(if self.save_id() == 0 { 2 } else { dest.0 })",
    );
    fs::write(&input, wrong_room)?;
    let result = check(&json)?;
    assert_eq!(result.status.code(), Some(1));
    let report: Value = serde_json::from_slice(&result.stdout)?;
    assert_eq!(report["door"]["target"], 1);
    assert_eq!(report["door"]["after"], 2);
    assert!(report["message"]
        .as_str()
        .unwrap()
        .contains("Turbine (ID 2)"));
    fs::write(&input, "invalid Rust")?;
    let broken = check(&json)?;
    assert!(!broken.status.success());
    assert!(String::from_utf8_lossy(&broken.stderr).contains("interaction.rs"));
    assert!(broken.stdout.is_empty());
    fs::write(&input, original)?;
    let mut invalid = moved.clone();
    invalid["rooms"][4]["objects"][4]["target"] = "Missing".into();
    fs::write(&world, serde_json::to_vec(&invalid)?)?;
    let invalid = check(&json)?;
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("missing room Missing"));
    for room in moved["rooms"].as_array_mut().unwrap() {
        room["objects"]
            .as_array_mut()
            .unwrap()
            .retain(|o| o["kind"] != "door");
    }
    fs::write(&world, serde_json::to_vec(&moved)?)?;
    let empty = check(&json)?;
    assert!(!empty.status.success());
    assert!(String::from_utf8_lossy(&empty.stderr).contains("no doors to check"));
    for flag in ["--compare", "--pyboy", "tests/route.json"] {
        assert_eq!(check(&["test", "--rules", flag])?.status.code(), Some(2));
    }
    assert_eq!(check(&["test", "--json"])?.status.code(), Some(2));
    Ok(())
}

#[test]
fn rules_check_plain_and_unsupported_projects() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    for starter in ["relay", "blank"] {
        let game = tmp.path().join(starter);
        project(&game, starter)?;
        let result = Command::new(RGB)
            .current_dir(game)
            .args(["test", "--rules"])
            .output()?;
        assert_eq!(result.status.success(), starter == "relay");
        if starter == "relay" {
            assert!(String::from_utf8_lossy(&result.stdout).contains("9216 checks"));
        } else {
            assert!(String::from_utf8_lossy(&result.stderr).contains("requires a relay"));
        }
    }
    Ok(())
}

#[test]
fn rules_detect_consistent_but_wrong_gates_and_reactions() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let game = tmp.path().join("signal");
    project(&game, "relay-rules")?;
    let dir = game.join("tests/rules");
    fs::create_dir(&dir)?;
    let file = dir.join("expectations.json");
    let check = |suite: &Value, pass: bool| -> Result<Value> {
        fs::write(&file, serde_json::to_vec(suite)?)?;
        let output = Command::new(RGB)
            .current_dir(&game)
            .args(["test", "--rules", "--json"])
            .output()?;
        let result: Value = serde_json::from_slice(&output.stdout)
            .with_context(|| String::from_utf8_lossy(&output.stderr).into_owned())?;
        assert_eq!(result["version"], 2);
        assert_eq!(
            output.status.code(),
            Some(if pass { 0 } else { 1 }),
            "{result}"
        );
        assert_eq!(result["passed"], pass, "{result}");
        Ok(result)
    };
    let doc = game.join("assets/studio.json");
    let mut world: Value = serde_json::from_slice(&fs::read(&doc)?)?;
    world["rooms"].as_array_mut().unwrap().swap(0, 4);
    let bytes = serde_json::to_vec(&world)?;
    fs::write(&doc, &bytes)?;
    let mut door = serde_json::json!({"version":1,"cases":[
        {"room":0,"x":17,"y":9,"expect":{"kind":"door","target":1,"require_on":[1],"require_off":[4],"locked_period":950}}
    ]});
    let issue = &check(&door, false)?["expectation"];
    assert_eq!(issue["cleared"], true);
    assert_eq!(issue["power"], 0);
    assert_eq!(issue["room"], 0);
    assert_eq!(issue["target"], 1);
    assert_eq!(issue["interaction"], false);
    assert_eq!(issue["expected"], "a locked door");
    assert_eq!(issue["actual"], "entry into room ID 1");
    let patch = |lesson: &str, reverse: bool| -> Result<()> {
        let mut cmd = Command::new("patch");
        if reverse {
            cmd.arg("-R");
        }
        assert!(cmd
            .current_dir(&game)
            .args(["-p1", "-i", lesson])
            .status()?
            .success());
        Ok(())
    };
    patch("host/dock.patch", false)?;
    let result = check(&door, true)?;
    assert_eq!(result["checks"], 9216);
    assert_eq!(result["observations"], 512);
    door["cases"][0]["expect"]["locked_period"] = 900.into();
    let bad = check(&door, false)?;
    assert_eq!(bad["expectation"]["interaction"], true);
    assert!(bad["message"].as_str().unwrap().contains("period 950"));
    patch("host/dock.patch", true)?;
    let mut keeper = serde_json::json!({"version":1,"cases":[
        {"room":8,"x":13,"y":9,"expect":{"kind":"keeper","power":3,"after":35,"period":1900}},
        {"room":8,"x":13,"y":9,"expect":{"kind":"keeper","power":35,"after":35,"period":1790}},
        {"room":8,"x":13,"y":9,"expect":{"kind":"keeper","power":1,"after":1,"period":950}}
    ]});
    let failure = check(&keeper, false)?;
    assert_eq!(
        failure["message"],
        "Lens · keeper at (13, 9) · case 1\nExpected one pulse with period 1900. Observed period 1790.\nStarting power 3\nCheck src/rules.rs · interaction and tests/rules/expectations.json."
    );
    let issue = &failure["expectation"];
    assert_eq!(issue["kind"], "keeper");
    assert_eq!(issue["slot"], 6);
    assert_eq!(issue["actual"], "period 1790");
    patch("lens.patch", false)?;
    let result = check(&keeper, true)?;
    assert_eq!(result["expectations"], 3);
    assert_eq!(result["observations"], 3);
    keeper["cases"][1]["expect"]["period"] = 1900.into();
    assert_eq!(check(&keeper, false)?["expectation"]["case"], 2);
    keeper["cases"][0]["expect"]["after"] = 3.into();
    assert_eq!(
        check(&keeper, false)?["expectation"]["actual"],
        "power 35 in room ID 8"
    );
    assert_eq!(fs::read(doc)?, bytes);
    assert!(!game.join("target").exists());
    Ok(())
}

#[test]
fn rules_reject_bad_or_unreachable_expectations_before_running_cargo() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let game = tmp.path().join("signal");
    project(&game, "relay")?;
    let dir = game.join("tests/rules");
    fs::create_dir(&dir)?;
    let file = dir.join("expectations.json");
    let reject = |message: &str| -> Result<()> {
        let output = Command::new(RGB)
            .current_dir(&game)
            .env("PATH", "")
            .args(["test", "--rules", "--json"])
            .output()?;
        let diagnostic = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success() && output.stdout.is_empty());
        assert!(
            diagnostic.contains("tests/rules/expectations.json") && diagnostic.contains(message),
            "{diagnostic}"
        );
        Ok(())
    };
    let case = serde_json::json!({"room":0,"x":17,"y":9,"expect":{"kind":"door","target":1}});
    for (changes, message) in [
        (serde_json::json!({"require_on":[9]}), "outside"),
        (serde_json::json!({"require_on":[1,1]}), "duplicate"),
        (
            serde_json::json!({"require_on":[1],"require_off":[1]}),
            "both on and off",
        ),
        (serde_json::json!({"locked_period":2048}), "period"),
        (serde_json::json!({"require_onn":[1]}), "unknown field"),
    ] {
        let mut bad = case.clone();
        bad["expect"]
            .as_object_mut()
            .unwrap()
            .extend(changes.as_object().unwrap().clone());
        fs::write(
            &file,
            serde_json::to_vec(&serde_json::json!({"version":1,"cases":[bad]}))?,
        )?;
        reject(message)?;
    }
    for (suite, message) in [
        (serde_json::json!({"version":1,"cases":[]}), "1–64"),
        (serde_json::json!({"version":2,"cases":[case]}), "version"),
        (
            serde_json::json!({"version":1,"cases":[case,case]}),
            "duplicate",
        ),
        (
            serde_json::json!({"version":1,"cases":[{"room":0,"x":2,"y":7,"expect":case["expect"]}]}),
            "expected a door",
        ),
        (
            serde_json::json!({"version":1,"cases":[{"room":42,"x":2,"y":7,"expect":case["expect"]}]}),
            "missing room",
        ),
    ] {
        fs::write(&file, serde_json::to_vec(&suite)?)?;
        reject(message)?;
    }
    fs::write(&file, r#"{"version":1,"version":1,"cases":[]}"#)?;
    reject("duplicate")?;
    fs::rename(&dir, tmp.path().join("outside"))?;
    std::os::unix::fs::symlink(tmp.path().join("outside"), &dir)?;
    reject("linked folder")?;
    Ok(())
}

#[test]
fn rules_native_discovery_respects_override_and_reports_shadowing() -> Result<()> {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let home = root.join("test home");
    let game = root.join("relay");
    project(&game, "relay")?;
    fs::create_dir_all(home.join(".local/bin"))?;
    let old = home.join(".local/bin/rgb");
    fs::write(&old, "#!/bin/sh\nexit 42\n")?;
    fs::set_permissions(&old, fs::Permissions::from_mode(0o700))?;
    let other = root.join("other prefix");
    fs::create_dir(&other)?;
    let native = other.join("rgb");
    symlink(RGB, &native)?;
    let cli = |path: &Path| -> Result<Value> {
        let out = Command::new(RGB)
            .env("HOME", &home)
            .env("PATH", path)
            .args(["doctor", "--json"])
            .output()?;
        Ok(serde_json::from_slice::<Value>(&out.stdout)?["cli"].clone())
    };
    let info = cli(old.parent().unwrap())?;
    assert_eq!(info["path"], old.to_str().unwrap());
    assert_eq!(info["path_matches"], false);
    assert_eq!(cli(&other)?["path_matches"], true);
    assert_eq!(cli(root)?["path"], Value::Null);
    let mut play = Command::new(game.join("play"));
    play.env("HOME", &home)
        .env("RGB_CLI", &native)
        .args(["--test", "--rules", "--json"]);
    let out = play.output()?;
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&out.stdout)?["checks"],
        9216
    );
    assert_eq!(play.arg("--compare").output()?.status.code(), Some(2));
    Ok(())
}
