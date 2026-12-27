mod multicart;
mod starter;

#[cfg(test)]
#[path = "../../../examples/multicart-rom/src/input.rs"]
mod menu_input;

use std::env;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{self, Command};

const SCRIPT_TASKS: &[(&str, &str)] = &[
    ("demo", "tools/build-demo.sh"),
    ("verify-multicart", "tools/verify-multicart.sh"),
    (
        "verify-multicart-inspect",
        "tools/verify-multicart-inspect.sh",
    ),
    (
        "verify-multicart-return",
        "tools/verify-multicart-return.sh",
    ),
    ("verify-multicart-saves", "tools/verify-multicart-saves.sh"),
    ("lost-raven", "tools/build-lost-raven.sh"),
    ("verify-lost-raven", "tools/verify-lost-raven.sh"),
    ("pressure-plate", "tools/build-pressure-plate.sh"),
    ("verify-game-state", "tools/verify-game-state.sh"),
    ("verify-live-screen", "tools/verify-live-screen.sh"),
    ("verify-studio", "tools/studio/verify.sh"),
    ("verify-rom-tools", "tools/verify-rom-tools.sh"),
    ("verify-starter", "tools/verify-starter.sh"),
    ("verify-pocket-cpu", "tools/pocket/verify-cpu.sh"),
    ("verify-pocket-compat", "tools/pocket/verify-compat.sh"),
    ("verify-pocket", "tools/pocket/verify.sh"),
    ("verify-pocket-games", "tools/pocket/verify-games.sh"),
    ("verify-pocket-mcp", "tools/pocket/verify-mcp.sh"),
    ("verify-pocket-inspect", "tools/pocket/verify-inspect.sh"),
    ("verify-pocket-session", "tools/pocket/verify-session.sh"),
    ("verify-pocket-baseline", "tools/pocket/verify-baseline.sh"),
    (
        "verify-pocket-contracts",
        "tools/pocket/verify-contracts.sh",
    ),
    ("verify-pressure-plate", "tools/verify-pressure-plate.sh"),
    ("verify-target", "tools/verify-target.sh"),
    ("verify-oracle", "tools/verify-oracle.sh"),
    ("verify-generated", "tools/verify-generated.sh"),
    ("verify-benchmark", "tools/verify-benchmark.sh"),
    (
        "verify-compact-benchmark",
        "tools/verify-compact-benchmark.sh",
    ),
    (
        "verify-extended-benchmark",
        "tools/verify-extended-benchmark.sh",
    ),
    ("verify-frame-benchmark", "tools/verify-frame-benchmark.sh"),
    ("verify-input", "tools/verify-input.sh"),
    ("verify-target-vm", "tools/verify-target-vm.sh"),
    ("verify-demo", "tools/verify-demo.sh"),
    ("verify-viability", "tools/verify-viability.sh"),
    ("verify-pilot", "tools/verify-pilot.sh"),
    ("verify-profile", "tools/verify-vm-profile.sh"),
];

fn help() {
    println!("Usage: cargo xtask new-game <directory>");
    println!("       {}", multicart::USAGE);
    println!("       {}", multicart::VERIFY_PLAY_USAGE);
    println!("       cargo xtask chromatic <command> [options]");
    println!("       cargo xtask pocket <rom>");
    println!("       cargo xtask <task> [task ...]\n\nAvailable tasks:");
    println!("  new-game <directory>  Create a standalone Pressure Plate game");
    println!("  pocket <rom>          Build and launch RGB Pocket on macOS");
    println!("  chromatic --help      Inspect, back up, verify or program a Codex cartridge");
    println!("  verify\n  verify-vm");
    for (name, _) in SCRIPT_TASKS {
        println!("  {name}");
    }
}

fn run(cmd: &mut Command) -> io::Result<()> {
    let status = cmd
        .status()
        .map_err(|e| io::Error::new(e.kind(), format!("{cmd:?}: {e}")))?;
    if !status.success() {
        eprintln!("{cmd:?} failed with {status}.");
        process::exit(status.code().unwrap_or(1));
    }
    Ok(())
}

fn pocket(root: &Path, rom: &Path, derived: &Path) -> io::Result<()> {
    if !cfg!(target_os = "macos") {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "RGB Pocket requires macOS and Xcode",
        ));
    }
    let metadata = rom.symlink_metadata().map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("Cannot access {}: {error}", rom.display()),
        )
    })?;
    if !metadata.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("Expected a regular ROM file at {}", rom.display()),
        ));
    }

    const CONFIGURATION: &str = "Release";
    let destination = if cfg!(target_arch = "aarch64") {
        "platform=macOS,arch=arm64"
    } else {
        "platform=macOS,arch=x86_64"
    };
    println!("Building RGB Pocket…");
    run_pocket_command(
        Command::new("xcodebuild")
            .current_dir(root)
            .args([
                "-quiet",
                "-project",
                "apps/RGBPocket/RGBPocket.xcodeproj",
                "-scheme",
                "RGBPocket",
                "-configuration",
                CONFIGURATION,
                "-destination",
                destination,
                "-derivedDataPath",
            ])
            .arg(derived)
            .args(["CODE_SIGNING_ALLOWED=NO", "build"]),
    )?;
    println!("Opening {} in RGB Pocket…", rom.display());
    run_pocket_command(
        Command::new("open")
            .arg("-n")
            .arg(
                derived
                    .join("Build/Products")
                    .join(CONFIGURATION)
                    .join("RGBPocket.app"),
            )
            .args(["--args", "--rom"])
            .arg(rom),
    )
}

fn run_pocket_command(cmd: &mut Command) -> io::Result<()> {
    let status = cmd
        .status()
        .map_err(|error| io::Error::new(error.kind(), format!("{cmd:?}: {error}")))?;
    if !status.success() {
        return Err(io::Error::other(format!("{cmd:?} failed with {status}")));
    }
    Ok(())
}

fn play_multicart(root: &Path, options: multicart::Options) -> io::Result<()> {
    if options.play && !cfg!(target_os = "macos") {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "multicart --play requires macOS and Xcode",
        ));
    }
    let mut build = Command::new("sh");
    build
        .current_dir(root)
        .arg("tools/build-multicart.sh")
        .args(options.games)
        .env(
            "RGB_MULTICART_INSPECT",
            if options.inspect { "1" } else { "0" },
        )
        .env("RGB_MULTICART_SAVE", if options.save { "1" } else { "0" })
        .env_remove("RGB_MULTICART_LAUNCH_OUT");
    if !options.play {
        return run(&mut build);
    }
    let launch = multicart::launch_directory(root)?;
    run(build.env("RGB_MULTICART_LAUNCH_OUT", &launch))?;
    let rom = launch.join("rgb-multicart.gbc");
    if let Err(error) = pocket(root, &rom, &launch.join("DerivedData")) {
        return Err(io::Error::new(
            error.kind(),
            format!("Could not launch {} in RGB Pocket: {error}", rom.display()),
        ));
    }
    Ok(())
}

fn verify_vm() -> io::Result<()> {
    run(Command::new("cargo").args([
        "build",
        "-p",
        "rgb-host",
        "--bin",
        "rgb-trace",
        "--locked",
        "--offline",
    ]))?;
    let target = env::var_os("CARGO_TARGET_DIR")
        .filter(|dir| !dir.is_empty())
        .unwrap_or_else(|| "target".into());
    run(Command::new("python3")
        .arg("tools/test-vm-traces.py")
        .arg(PathBuf::from(target).join("debug/rgb-trace")))
}

fn verify() -> io::Result<()> {
    verify_vm()?;
    // Workspace feature unification otherwise skips the compact scheduler.
    run(Command::new("cargo").args([
        "test",
        "-p",
        "rgb-vm",
        "--no-default-features",
        "--locked",
        "--offline",
    ]))?;
    run(Command::new("python3").args(["-B", "tools/chromatic/test_chromatic.py"]))?;
    run(Command::new("python3").args(["-B", "tools/test_development.py"]))?;
    run(Command::new("python3").args(["-B", "tools/test-starter.py", "--launchers"]))?;
    run(Command::new("python3").args(["-B", "tools/test-multicart-layout.py"]))?;
    run(Command::new("python3").args(["-B", "tools/test-inspection-contract.py"]))?;
    run(Command::new("python3").args(["-B", "tools/test-compact-benchmark.py"]))?;
    run(Command::new("python3").args(["-B", "tools/test-extended-benchmark.py"]))?;
    run(Command::new("cargo").args(["fmt", "--all", "--check"]))?;
    run(Command::new("cargo").args(["test", "--workspace", "--locked", "--offline"]))?;
    run(Command::new("cargo").args([
        "clippy",
        "--workspace",
        "--all-targets",
        "--locked",
        "--offline",
        "--",
        "-D",
        "warnings",
    ]))?;
    for script in [
        "tools/verify-reference.sh",
        "tools/verify-oracle.sh",
        "tools/test-reference-checks.sh",
        "tools/build-benchmark.sh",
        "tools/verify-frame-benchmark.sh",
        "tools/build-extended-benchmark.sh",
        "tools/verify-extended-benchmark.sh",
        "tools/verify-compact-benchmark.sh",
    ] {
        run(Command::new("sh").args(["-n", script]))?;
    }
    run(Command::new("sh").args(["-c", "jq -e . compatibility/trace-v1.schema.json reference/oracle/builds.json compatibility/fixtures/*.json >/dev/null"]))?;
    run(Command::new("sh").arg("tools/test-reference-checks.sh"))?;
    run(Command::new("sh").arg("tools/verify-reference.sh"))
}

fn single_path(mut args: impl Iterator<Item = String>, usage: &str) -> io::Result<PathBuf> {
    match (args.next(), args.next()) {
        (Some(path), None) if !path.is_empty() => Ok(env::current_dir()?.join(path)),
        _ => {
            eprintln!("Usage: cargo xtask {usage}");
            process::exit(2);
        }
    }
}

fn main() -> io::Result<()> {
    let mut tasks = env::args().skip(1).peekable();
    if matches!(
        tasks.peek().map(String::as_str),
        None | Some("help" | "-h" | "--help")
    ) {
        help();
        return Ok(());
    }

    // The scripts resolve fixture paths from the workspace root.
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    if tasks.peek().map(String::as_str) == Some("chromatic") {
        // Keep the caller's working directory for ROM and backup paths.
        return run(Command::new("python3")
            .arg("-B")
            .arg(root.join("tools/chromatic/cli.py"))
            .args(tasks.skip(1)));
    }
    if tasks.peek().map(String::as_str) == Some("multicart") {
        let Some(options) = multicart::parse(tasks.skip(1)) else {
            eprintln!("Usage: {}", multicart::USAGE);
            process::exit(2);
        };
        return play_multicart(&root, options);
    }
    if tasks.peek().map(String::as_str) == Some("verify-multicart-play") {
        let Some(scenario) = multicart::play_scenario(tasks.skip(1)) else {
            eprintln!("Usage: {}", multicart::VERIFY_PLAY_USAGE);
            process::exit(2);
        };
        return run(Command::new("sh")
            .current_dir(&root)
            .arg("tools/verify-multicart-play.sh")
            .arg(scenario));
    }
    if tasks.peek().map(String::as_str) == Some("pocket") {
        let rom = single_path(tasks.skip(1), "pocket <rom>")?;
        if let Err(error) = pocket(&root, &rom, &root.join("target/rgb-pocket/DerivedData")) {
            eprintln!("Could not launch RGB Pocket: {error}");
            process::exit(1);
        }
        return Ok(());
    }
    if tasks.peek().map(String::as_str) == Some("new-game") {
        tasks.next();
        let identity = if tasks.peek().map(String::as_str) == Some("--name") {
            tasks.next();
            Some(tasks.next().ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "missing project name")
            })?)
        } else {
            None
        };
        let template =
            if identity.is_some() && tasks.peek().map(String::as_str) == Some("--template") {
                tasks.next();
                tasks.next().ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "missing template")
                })?
            } else {
                "top-down".to_string()
            };
        let destination = single_path(
            tasks,
            "new-game [--name NAME [--template TEMPLATE]] <directory>",
        )?;
        if let Err(error) = starter::create(&root, &destination, identity.as_deref(), &template) {
            eprintln!(
                "Could not create the game at {}: {error}",
                destination.display()
            );
            process::exit(1);
        }
        let directory = destination.display().to_string().replace('\'', "'\\''");
        println!("Build and play your new game with\n  cd '{directory}'\n  rgb build\n  rgb play\nOr use ./play directly.");
        return Ok(());
    }
    env::set_current_dir(root)?;
    for task in tasks {
        match task.as_str() {
            "verify" => verify()?,
            "verify-vm" => verify_vm()?,
            name => match SCRIPT_TASKS.iter().find(|(task, _)| *task == name) {
                Some((_, script)) if matches!(name, "verify-pilot" | "verify-profile") => {
                    run(Command::new("sh").args([
                        "tools/run-target.sh",
                        "python3",
                        "tools/reproduce-pilot.py",
                        script,
                    ]))?;
                }
                // Host tools, Pocket and Arcade coordinate their own host and target subprocesses.
                Some((_, script))
                    if matches!(name, "verify-rom-tools" | "verify-studio")
                        || name.starts_with("verify-pocket")
                        || name.starts_with("verify-multicart") =>
                {
                    run(Command::new("sh").arg(script))?;
                }
                Some((_, script)) => {
                    run(Command::new("sh").args(["tools/run-target.sh", "sh", script]))?
                }
                None => {
                    eprintln!("Unknown task '{name}'. Run cargo xtask --help to list tasks.");
                    process::exit(2);
                }
            },
        }
    }
    Ok(())
}
