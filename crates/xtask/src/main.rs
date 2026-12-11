mod starter;

use std::env;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{self, Command};

const SCRIPT_TASKS: &[(&str, &str)] = &[
    ("demo", "tools/build-demo.sh"),
    ("lost-raven", "tools/build-lost-raven.sh"),
    ("verify-lost-raven", "tools/verify-lost-raven.sh"),
    ("pressure-plate", "tools/build-pressure-plate.sh"),
    ("verify-game-state", "tools/verify-game-state.sh"),
    ("verify-live-screen", "tools/verify-live-screen.sh"),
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
    ("verify-input", "tools/verify-input.sh"),
    ("verify-target-vm", "tools/verify-target-vm.sh"),
    ("verify-demo", "tools/verify-demo.sh"),
    ("verify-viability", "tools/verify-viability.sh"),
    ("verify-pilot", "tools/verify-pilot.sh"),
    ("verify-profile", "tools/verify-vm-profile.sh"),
];

fn help() {
    println!("Usage: cargo xtask new-game <directory>\n       cargo xtask <task> [task ...]\n\nAvailable tasks:\n  new-game <directory>  Create a standalone Pressure Plate game\n  verify\n  verify-vm");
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
    run(Command::new("python3").args(["-B", "tools/test-inspection-contract.py"]))?;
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
    ] {
        run(Command::new("sh").args(["-n", script]))?;
    }
    run(Command::new("sh").args(["-c", "jq -e . compatibility/trace-v1.schema.json reference/oracle/builds.json compatibility/fixtures/*.json >/dev/null"]))?;
    run(Command::new("sh").arg("tools/test-reference-checks.sh"))?;
    run(Command::new("sh").arg("tools/verify-reference.sh"))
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
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if tasks.peek().map(String::as_str) == Some("new-game") {
        tasks.next();
        let directory = match (tasks.next(), tasks.next()) {
            (Some(path), None) if !path.is_empty() => path,
            _ => {
                eprintln!("Usage: cargo xtask new-game <directory>");
                process::exit(2);
            }
        };
        let destination = env::current_dir()?.join(directory);
        if let Err(error) = starter::create(&root, &destination) {
            eprintln!(
                "Could not create the game at {}: {error}",
                destination.display()
            );
            process::exit(1);
        }
        let directory = destination.display().to_string().replace('\'', "'\\''");
        println!("Build and play your new game with\n  cd '{directory}'\n  ./play");
        return Ok(());
    }
    env::set_current_dir(root)?;
    for task in tasks {
        match task.as_str() {
            "verify" => verify()?,
            "verify-vm" => verify_vm()?,
            name => match SCRIPT_TASKS.iter().find(|(task, _)| *task == name) {
                Some((_, script)) if matches!(name, "verify-pilot" | "verify-profile") => {
                    run(Command::new("python3").args(["tools/reproduce-pilot.py", script]))?;
                }
                Some((_, script)) => run(Command::new("sh").arg(script))?,
                None => {
                    eprintln!("Unknown task '{name}'. Run cargo xtask --help to list tasks.");
                    process::exit(2);
                }
            },
        }
    }
    Ok(())
}
