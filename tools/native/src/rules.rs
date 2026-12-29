// SPDX-License-Identifier: MIT
//! Run the same door check as the starter, against freshly compiled world data.
use crate::{common, project};
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

mod expectations;

// Keep the runner and generated assets private. No dependency on a prior ROM
// build, the game's optional host/ directory or a writable project tree.
fn copy_inputs(path: &Path, dest: &Path, remaining: &mut usize) -> Result<()> {
    ensure!(path.components().count() < 24, "project too deeply nested");
    let kind = path.symlink_metadata()?.file_type();
    let out = dest.join(path);
    if kind.is_dir() {
        fs::create_dir_all(out)?;
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            if entry.file_name() != "target" && entry.file_name() != ".git" {
                copy_inputs(&entry.path(), dest, remaining)?;
            }
        }
    } else {
        ensure!(kind.is_file(), "expected regular input {}", path.display());
        let data = common::read(path, (*remaining).min(16 * 1024 * 1024) as u64)?;
        *remaining -= data.len();
        fs::write(out, data)?;
    }
    Ok(())
}

fn run(
    assets: rgb_rom::studio::Assets,
    requests: &[u8],
    audio: Option<&rgb_rom::audio::Compiled>,
) -> Result<(bool, String, String)> {
    let temp = tempfile::tempdir()?;
    let base = temp.path();
    let mut remaining = 64 * 1024 * 1024;
    ensure!(!Path::new("crates").is_symlink(), "symlinked crates folder");
    for path in ["src", "crates/rgb-game", "crates/rgb-hal"] {
        copy_inputs(Path::new(path), base, &mut remaining)?;
    }
    let dir = base.join("assets");
    fs::create_dir(&dir)?;
    fs::write(dir.join("cells.bin"), assets.cells)?;
    fs::write(dir.join("objects.bin"), assets.objects)?;
    fs::write(dir.join("tiles.bin"), assets.tiles)?;
    if let Some(a) = audio {
        fs::write(dir.join("audio.bin"), &a.bytes)?;
    }
    let host = base.join("host");
    fs::create_dir(&host)?;
    macro_rules! embed {
        ($file:literal) => {
            fs::write(
                host.join($file),
                include_bytes!(concat!(
                    "../../../examples/pressure-plate-rom/templates/relay-rules/host/",
                    $file
                )),
            )?
        };
    }
    embed!("Cargo.toml");
    embed!("Cargo.lock");
    fs::write(host.join("requests.bin"), requests)?;
    let harness =
        include_str!("../../../examples/pressure-plate-rom/templates/relay-rules/host/quest.rs");
    let source = if audio.is_some() {
        let step = "game.step(&mut screen, &mut file);";
        ensure!(
            harness.matches(step).count() == 2,
            "unexpected rules harness"
        );
        ensure!(
            harness.matches("struct Port {").count() == 1,
            "unexpected rules port"
        );
        harness
            .replace(
                "struct Port {",
                "struct Port { audio: RefCell<Option<rgb_game::audio::Player>>,",
            )
            .replace(
                step,
                &format!("let from = game.id; {step} observe_audio(&port, from, &game);"),
            )
    } else {
        harness.to_owned()
    };
    fs::write(
        host.join("quest.rs"),
        source + "\n" + include_str!("rules/observe.rs"),
    )?;
    let (ok, out, err) = common::capture(
        Command::new("cargo")
            .current_dir(host)
            .env(
                "RUSTFLAGS",
                if audio.is_some() {
                    "--cfg studio_audio"
                } else {
                    ""
                },
            )
            .env_remove("CARGO_ENCODED_RUSTFLAGS")
            .env_remove("CARGO_BUILD_TARGET")
            .env_remove("CARGO_TARGET_DIR")
            .args([
                "test",
                "--quiet",
                "--locked",
                "--offline",
                "--test",
                "quest",
                "rgb_observe",
                "--",
                "--exact",
                "--nocapture",
            ]),
        120,
    )?;
    let read = |file| -> Result<String> {
        Ok(String::from_utf8_lossy(&common::bounded(file, 4 * 1024 * 1024)?).into_owned())
    };
    Ok((ok, read(out)?, read(err)?))
}

fn failure(rooms: &[Value], record: &str, rules: bool) -> Result<Value> {
    let (from, x, y, power, cleared, tile, after, clock, hits): (
        u8,
        u8,
        u8,
        u8,
        bool,
        i16,
        u8,
        u8,
        u8,
    ) = serde_json::from_str(record)?;
    let id = |(i, room): (usize, &Value)| room["id"].as_u64().unwrap_or(i as u64);
    let room = rooms
        .iter()
        .enumerate()
        .find(|r| id(*r) == u64::from(from))
        .context("unknown room in door report")?
        .1;
    let (slot, door) = room["objects"]
        .as_array()
        .context("missing objects")?
        .iter()
        .enumerate()
        .find(|(_, o)| o["kind"] == "door" && o["x"] == x && o["y"] == y)
        .context("missing door in reported room")?;
    let target = rooms
        .iter()
        .enumerate()
        .find(|(_, r)| r["name"] == door["target"])
        .map(id)
        .context("missing door destination")?;
    let name = room["name"].as_str().context("missing room name")?;
    let dest = door["target"]
        .as_str()
        .context("missing destination name")?;
    let base = door["tile"].as_i64().context("missing tile")? as i16;
    let look = match tile {
        -1 => "was not drawn".into(),
        t if t == base => "looks closed".into(),
        t if t == base + 1 => "looks open".into(),
        _ => format!("shows an unexpected tile ({tile})"),
    };
    let reached = rooms
        .iter()
        .enumerate()
        .find(|r| id(*r) == u64::from(after))
        .and_then(|(_, r)| r["name"].as_str())
        .map_or_else(
            || format!("room ID {after}"),
            |s| format!("{s} (ID {after})"),
        );
    let action = if hits != 0 {
        "The player was hit".into()
    } else if clock == 0 {
        format!("Pressing A entered {reached}")
    } else if after == from {
        "Pressing A did not open the door".into()
    } else {
        format!("Pressing A moved the player to {reached} without resetting the clock")
    };
    let lamps = (0..8)
        .filter(|i| power & (1 << i) != 0)
        .map(|i| (i + 1).to_string())
        .collect::<Vec<_>>()
        .join(", ");
    let lit = if lamps.is_empty() { "none" } else { &lamps };
    let mask = if cleared { "cleared" } else { "authored" };
    let source = if rules {
        "src/rules.rs · requirement"
    } else {
        "src/interaction.rs · powered"
    };
    let message = format!("{name} → {dest} · door at ({x}, {y})\nThe door {look}. {action}.\nLamps on: {lit} (power {power}) · {mask} masks\nCheck {source} and the interaction.");
    Ok(json!({"version":1, "passed":false, "message":message,
        "door":{"instance":door["id"],"definition":door["definition"],"room":from,"target":target,"slot":slot,"x":x,"y":y,"power":power,
        "cleared":cleared,"tile":tile,"after":after,"clock":clock,"hits":hits}}))
}

pub fn check(json: bool) -> Result<bool> {
    ensure!(
        project::version()? == 2
            && Path::new("src/interaction.rs").is_file()
            && Path::new("assets/studio.json").is_file(),
        "test --rules requires a relay or relay-rules game"
    );
    let src = common::read("assets/studio.json", 1048576)?;
    let world = common::parse(&src)?;
    let assets = rgb_rom::studio::compile(&src).map_err(|e| anyhow::anyhow!("{e}"))?;
    let audio = if Path::new("src/soundtrack.rs").try_exists()? {
        let doc = common::read("assets/audio.json", 1048576)?;
        Some(
            rgb_rom::audio::compile(
                &world,
                &doc,
                16384 - assets.cells.len() - assets.objects.len(),
                &[],
            )
            .map_err(|e| anyhow::anyhow!("{e}"))?,
        )
    } else {
        None
    };
    let world = if world["version"] == 3 {
        rgb_rom::objects::view(&world).map_err(|e| anyhow::anyhow!("{e}"))?
    } else {
        world
    };
    let rooms = world["rooms"].as_array().context("missing rooms")?;
    let doors = rooms
        .iter()
        .flat_map(|r| r["objects"].as_array().into_iter().flatten())
        .filter(|o| o["kind"] == "door")
        .count();
    ensure!(doors > 0, "no doors to check in assets/studio.json");
    let mut cases = expectations::load(rooms).context(expectations::FILE)?;
    let (ok, out, err) = run(assets, &expectations::requests(&cases), audio.as_ref())?;
    let rules = Path::new("src/rules.rs").is_file();
    let mut report = if ok {
        let mut counts = out.lines().filter_map(|l| l.strip_prefix("RGB_DOORS "));
        ensure!(
            counts.next() == Some(doors.to_string().as_str()) && counts.next().is_none(),
            "incomplete door check, expected {doors} doors"
        );
        let checks = doors * 512;
        let mut report = json!({"version":1,"passed":true,"doors":doors,"checks":checks,
            "message":format!("PASS · {doors} doors · 256 lamp states · authored and cleared masks · {checks} checks")});
        expectations::evaluate(&mut cases, &out, rules, &mut report)?;
        if world["version"] == 3 && report["expectation"].is_object() {
            let e = &mut report["expectation"];
            let room = rooms
                .iter()
                .find(|r| r["id"] == e["room"])
                .context("missing expectation room")?;
            let a =
                &room["objects"][e["slot"].as_u64().context("missing expectation slot")? as usize];
            e["instance"] = a["id"].clone();
            e["definition"] = a["definition"].clone();
        }
        report
    } else if let Some(line) = err.lines().find_map(|l| l.strip_prefix("RGB_DOOR ")) {
        failure(rooms, line, rules)?
    } else {
        bail!("Could not test door rules. Check the relay sources and host compiler.\n{err}\n{out}")
    };
    if let Some(a) = audio {
        let mut events = Vec::new();
        for line in out.lines().filter_map(|l| l.strip_prefix("RGB_AUDIO ")) {
            let [from, event, to, track, effect, update, channels, tick, object, arrival, departure]: [u16; 11] =
                serde_json::from_str(line)?;
            let source = rooms.get(usize::from(from)).context("bad source")?;
            let slot = usize::from(event.checked_sub(2).context("bad event")? / 2);
            let mut requests = Vec::new();
            let mut accepted = false;
            for (origin, id) in [
                ("object", object),
                ("arrival", arrival),
                ("departure", departure),
            ] {
                if id == 0 {
                    continue;
                }
                let played = !accepted && id == effect;
                accepted |= played;
                requests.push(json!({"source":origin,"effect":id,"accepted":played}));
            }
            events.push(json!({"from":source["id"],"instance":source["objects"][slot]["id"],"requests":requests,
              "event":if event%2==0 {"success"}else{"locked"},"to":rooms.get(usize::from(to)).context("bad destination")?["id"],
              "track":track,"effect":effect,"update":update,"channel_mask":channels,"tick":tick}));
        }
        report["audio"] = json!({"events":events,"assets":a.report["assets"]});
    }
    if json {
        println!("{report}");
    } else {
        println!("{}", report["message"].as_str().unwrap());
    }
    Ok(report["passed"] == true)
}
