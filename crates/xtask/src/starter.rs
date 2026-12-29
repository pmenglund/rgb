#[path = "../../../tools/rom/src/identity.rs"]
mod identity;

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

fn populate(root: &Path, dest: &Path, identity: Option<&str>, template: &str) -> io::Result<()> {
    let game = root.join("examples/pressure-plate-rom");
    for dir in [
        "src",
        "assets",
        "tools/rom/src/bin",
        "reference",
        "LICENSES",
        "crates/rgb-hal/src",
        "crates/rgb-inspect/src",
        "crates/rgb-target/src",
    ] {
        fs::create_dir_all(dest.join(dir))?;
    }
    for file in [
        "src/game.rs",
        "src/art.rs",
        "src/inspection.rs",
        "src/inspect_fields.rs",
        "inspect-objects.json",
        "src/lib.rs",
        "assets/tiles.bin",
        "assets/cells.bin",
        "Cargo.lock",
        "header.toml",
    ] {
        fs::copy(game.join(file), dest.join(file))?;
    }
    // Both RGB dependencies travel with the new game.
    let manifest = fs::read_to_string(game.join("Cargo.toml"))?;
    fs::write(
        dest.join("Cargo.toml"),
        manifest.replace("../../crates/", "crates/"),
    )?;
    for file in [
        "crates/rgb-hal/Cargo.toml",
        "crates/rgb-hal/src/lib.rs",
        "crates/rgb-target/Cargo.toml",
        "crates/rgb-target/src/lib.rs",
        "reference/rust-target.json",
        "tools/target-env.sh",
        "tools/managed_tools.py",
        "tools/check-target-toolchain.sh",
        "tools/rgb-emulator",
        "tools/rgb-pocket",
        "tools/rom-tool",
        "tools/rom/Cargo.toml",
        "tools/rom/Cargo.lock",
        "tools/rom/src/lib.rs",
        "tools/rom/src/metasprite.rs",
        "tools/rom/src/project.rs",
        "tools/rom/src/assets.rs",
        "tools/rom/src/studio.rs",
        "tools/rom/src/objects.rs",
        "tools/rom/src/audio.rs",
        "tools/rom/src/identity.rs",
        "tools/rom/src/bin/inspect.rs",
        "tools/rgb_screen.py",
        "tools/frame_png.py",
        "tools/game_inspection.py",
        "tools/generate-inspection.py",
        "crates/rgb-inspect/Cargo.toml",
        "crates/rgb-inspect/src/lib.rs",
        "LICENSE",
        "LICENSES/Rust-GB-MIT.txt",
        "LICENSES/Rust-MIT.txt",
        "LICENSES/SM83-builtins.txt",
    ] {
        fs::copy(root.join(file), dest.join(file))?;
    }
    fs::copy(game.join("starter-play.sh"), dest.join("play"))?;
    fs::copy(game.join("starter-agents.md"), dest.join("AGENTS.md"))?;
    fs::copy(game.join("starter-guide.md"), dest.join("README.md"))?;
    if let Some(name) = identity {
        identity::validate("name", name)
            .map_err(|error| io::Error::new(ErrorKind::InvalidInput, error))?;
        let objects = template == "objects";
        let use_rules = objects || template == "relay-rules";
        let template = if use_rules { "relay" } else { template };
        if !matches!(
            template,
            "top-down"
                | "blank"
                | "platformer"
                | "dungeon"
                | "relay"
                | "guards"
                | "layers"
                | "camera"
        ) {
            return Err(io::Error::new(ErrorKind::InvalidInput, "unknown template"));
        }
        fs::create_dir(dest.join("assets/rooms"))?;
        fs::create_dir(dest.join("tests"))?;
        fs::copy(
            root.join("tools/game_test.py"),
            dest.join("tools/game_test.py"),
        )?;
        if matches!(
            template,
            "dungeon" | "relay" | "guards" | "layers" | "camera"
        ) {
            adventure(root, dest, template, objects)?;
            if template == "relay" {
                let variant = if use_rules { "relay-rules" } else { "relay" };
                let source = game.join("templates").join(variant);
                fs::copy(
                    if objects {
                        source.with_file_name("objects").join("src/interaction.rs")
                    } else {
                        source.join("src/interaction.rs")
                    },
                    dest.join("src/interaction.rs"),
                )?;
                if objects {
                    fs::copy(source.join("src/rules.rs"), dest.join("src/rules.rs"))?;
                } else if use_rules {
                    let guide = fs::read_to_string(dest.join("README.md"))?;
                    let rules = fs::read_to_string(source.join("rules.md"))?;
                    fs::write(dest.join("README.md"), format!("{rules}\n{guide}"))?;
                    fs::create_dir(dest.join("host"))?;
                    fs::write(dest.join("host/.gitignore"), "/target/\n")?;
                    for file in [
                        "src/rules.rs",
                        "host/Cargo.toml",
                        "host/Cargo.lock",
                        "host/quest.rs",
                        "host/dock.patch",
                        "lens.patch",
                    ] {
                        fs::copy(source.join(file), dest.join(file))?;
                    }
                }
            }
        } else {
            starter_room(&game, dest, template)?;
        }
        let title = name.replace(['-', '_'], " ").to_ascii_uppercase();
        let title = title[..title.len().min(15)].trim();
        for file in ["Cargo.toml", "Cargo.lock"] {
            let path = dest.join(file);
            let text = fs::read_to_string(&path)?;
            fs::write(
                path,
                text.replace("name = \"pressure-plate\"", &format!("name = \"{name}\"")),
            )?;
        }
        let mapper = if matches!(template, "dungeon" | "relay" | "guards" | "layers") {
            "\"MBC5+RAM+BATTERY\"\nram_size = 2"
        } else {
            "\"Rom\""
        };
        fs::write(
            dest.join("header.toml"),
            format!("title = \"{title}\"\ncgb_flag = \"None\"\ncartridge_type = {mapper}\n"),
        )?;
        let config = format!("[game]\nname = \"{name}\"\ntitle = \"{title}\"\noutput = \"{name}\"\ntarget = \"dmg\"\n");
        fs::write(dest.join("rgb.toml"), config)?;
        let controls = match template {
            "camera" => "Hold the D-pad to explore the crossroads. Try diagonals and follow a road to the edge.",
            "layers" => "Move one square per press. Press A to use a switch or door.",
            "guards" => "Left, Up, Right and Down defeat guards A through D. Start resets the room.",
            "relay" if objects => "Walk east to the door and press A. Select saves. B resets the room or skips dialogue.",
            "relay" => "Move with the directional pad. Press A on relays and lifts to reach the beacon. B resets the deck or skips dialogue. Select saves. Start restarts.",
            "dungeon" => "Walk west, dodge the bat and collect the key. Return east and press A at the chest. Select saves. Start restarts after victory.",
            "platformer" => "Hold Left or Right to run. Press A to jump between platforms.",
            "blank" => "Use the directional pad to move.",
            _ => "Use the directional pad to reach the pressure plate.",
        };
        fs::write(
            dest.join("PLAY.md"),
            format!(
                "# {title}\n\nOpen the cartridge in a compatible Game Boy emulator. {controls}\n"
            ),
        )?;
        fs::write(dest.join(".rgb-project"), "rgb-starter-v2\n")?;
    } else {
        fs::write(dest.join(".rgb-project"), "rgb-starter-v1\n")?;
    }
    fs::write(dest.join(".gitignore"), "/target/\n")
}

fn starter_room(game: &Path, dest: &Path, template: &str) -> io::Result<()> {
    let templates = game.join("templates");
    for name in ["tiles.png", "player.png"] {
        fs::copy(templates.join(name), dest.join("assets").join(name))?;
    }
    fs::copy(
        templates.join(format!("{template}.json")),
        dest.join("assets/rooms/start.json"),
    )?;
    fs::copy(
        templates.join(format!("{template}.test.json")),
        dest.join("tests/smoke.json"),
    )?;
    let mut guide = fs::read_to_string(templates.join("authoring.md"))?;
    guide.push('\n');
    let original = fs::read_to_string(game.join("starter-guide.md"))?;
    if template == "top-down" {
        guide.push_str(&original);
    } else {
        for name in ["lib.rs", "inspect_fields.rs"] {
            fs::copy(templates.join(name), dest.join("src").join(name))?;
        }
        fs::copy(
            templates.join(format!("{template}.rs")),
            dest.join("src/game.rs"),
        )?;
        for file in ["src/art.rs", "inspect-objects.json"] {
            fs::remove_file(dest.join(file))?;
        }
        guide.push_str(if template == "blank" {
                "Press a direction to move one tile in the empty room. Add rules to step() in src/game.rs.\n\n"
            } else {
                "Hold Left or Right to run and press A to jump between platforms. Edit step() in src/game.rs to change the jump or gravity.\n\n"
            });
        guide.push_str(&original[original.find("## Source and notices").unwrap()..]);
        let instructions = fs::read_to_string(game.join("starter-agents.md"))?;
        fs::write(
            dest.join("AGENTS.md"),
            instructions.split("For either player").next().unwrap(),
        )?;
    }
    fs::write(dest.join("README.md"), guide)?;
    Ok(())
}

fn adventure(root: &Path, dest: &Path, template: &str, objects: bool) -> io::Result<()> {
    let src = root
        .join("examples/pressure-plate-rom/templates")
        .join(template);
    fs::create_dir_all(dest.join("crates/rgb-game/src"))?;
    for file in [
        "crates/rgb-game/Cargo.toml",
        "crates/rgb-game/src/lib.rs",
        "crates/rgb-game/src/camera.rs",
        "crates/rgb-game/src/metasprite.rs",
        "crates/rgb-game/src/rules.rs",
        "crates/rgb-game/src/audio.rs",
    ] {
        fs::copy(root.join(file), dest.join(file))?;
    }
    for file in [
        "src/art.rs",
        "inspect-objects.json",
        "assets/tiles.bin",
        "assets/cells.bin",
    ] {
        fs::remove_file(dest.join(file))?;
    }
    fs::create_dir(dest.join("tests/golden"))?;
    fs::copy(
        src.with_file_name("dungeon").join("Cargo.lock"),
        dest.join("Cargo.lock"),
    )?;
    if !matches!(template, "dungeon" | "camera") {
        let path = dest.join("Cargo.toml");
        fs::write(
            &path,
            fs::read_to_string(&path)?.replace("[features]", "[features]\ndefault = [\"gb-bank\"]"),
        )?;
    }
    for file in [
        "README.md",
        "AGENTS.md",
        "src/game.rs",
        "src/lib.rs",
        "src/inspect_fields.rs",
        "tests/smoke.json",
    ] {
        let source = if objects
            && matches!(
                file,
                "README.md"
                    | "tests/smoke.json"
                    | "src/game.rs"
                    | "src/lib.rs"
                    | "src/inspect_fields.rs"
            ) {
            src.with_file_name("objects")
        } else if matches!(template, "guards" | "layers") && file == "src/lib.rs" {
            src.with_file_name("relay")
        } else {
            src.clone()
        };
        fs::copy(source.join(file), dest.join(file))?;
    }
    if template == "dungeon" {
        fs::copy(
            src.join("assets/world.json"),
            dest.join("assets/save-layout.json"),
        )?;
    }
    let files: &[&str] = if objects {
        let library = src.with_file_name("objects");
        for path in ["assets/audio.json", "src/soundtrack.rs"] {
            fs::copy(library.join(path), dest.join(path))?;
        }
        fs::create_dir(dest.join(".rgb-studio"))?;
        fs::copy(
            library.join("settings.json"),
            dest.join(".rgb-studio/settings.json"),
        )?;
        fs::copy(
            library.join("assets/studio.json"),
            dest.join("assets/studio.json"),
        )?;
        &[]
    } else if template == "camera" {
        &[
            "assets/tiles.png",
            "assets/metasprite.json",
            "assets/sprites.png",
            "assets/world.json",
            "assets/rooms/grove.json",
            "assets/rooms/pond.json",
            "assets/rooms/meadow.json",
            "assets/rooms/orchard.json",
        ]
    } else if template == "layers" {
        &["assets/studio.json", "assets/collision.txt"]
    } else if template == "guards" {
        &["assets/studio.json", "assets/guards.txt"]
    } else if template == "relay" {
        &[
            "assets/studio.json",
            "tests/route.json",
            "tests/golden/dock.png",
            "tests/golden/keeper.png",
            "tests/golden/Sounding.png",
            "tests/golden/lit.png",
        ]
    } else {
        &[
            "assets/tiles.png",
            "assets/sprites.png",
            "assets/world.json",
            "assets/rooms/hall.json",
            "assets/rooms/crypt.json",
            "assets/rooms/vault.json",
            "tests/patrol.json",
            "tests/ambush.json",
            "tests/golden/hall.png",
            "tests/golden/locked.png",
            "tests/golden/walk.png",
            "tests/golden/crypt.png",
            "tests/golden/pickup.png",
            "tests/golden/return.png",
            "tests/golden/vault.png",
            "tests/golden/win.png",
        ]
    };
    for file in files {
        fs::copy(src.join(file), dest.join(file))?;
    }
    let manifest = dest.join("Cargo.toml");
    fs::write(
        &manifest,
        fs::read_to_string(&manifest)?.replace(
            "[dependencies]",
            "[dependencies]\nrgb-game = { path = \"crates/rgb-game\" }",
        ),
    )?;
    Ok(())
}

fn staging_directory(parent: &Path, destination: &Path) -> io::Result<PathBuf> {
    for n in 0.. {
        let dir = parent.join(format!(".rgb-new-game-{}-{n}", std::process::id()));
        if dir == destination {
            continue;
        }
        match fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    unreachable!()
}

pub fn create(
    root: &Path,
    destination: &Path,
    identity: Option<&str>,
    template: &str,
) -> io::Result<()> {
    let permissions = match fs::symlink_metadata(destination) {
        Ok(meta) if meta.is_dir() && fs::read_dir(destination)?.next().is_none() => {
            Some(meta.permissions())
        }
        Ok(_) => {
            return Err(io::Error::new(
                ErrorKind::AlreadyExists,
                "destination already exists. Choose a new or empty directory.",
            ))
        }
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    let parent = destination
        .parent()
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "missing parent directory"))?;
    let stage = staging_directory(parent, destination)?;
    let result = populate(root, &stage, identity, template).and_then(|()| {
        if let Some(mode) = permissions {
            fs::set_permissions(&stage, mode)?;
        }
        fs::rename(&stage, destination)
    });
    if result.is_err() {
        fs::remove_dir_all(&stage)?;
    }
    result
}
