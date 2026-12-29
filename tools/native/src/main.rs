// SPDX-License-Identifier: MIT
mod cartridge;
mod common;
mod distribution;
mod editor;
mod export;
mod launch;
mod managed;
mod picker;
mod player;
mod prebuilt;
mod project;
mod protocol;
mod rooms;
mod rules;
mod scenario;
mod setup;
mod studio;
mod toolchain;
mod usb;
#[rustfmt::skip]
#[path="../../../crates/xtask/src/starter.rs"]
mod starter;
use anyhow::{ensure, Result};
use clap::{Parser, Subcommand};
use std::{path::PathBuf, process::ExitCode};

#[derive(Parser)]
#[command(
    name = "rgb",
    version,
    about = "Build and play RGB games. Cartridge writes require explicit confirmation."
)]
struct Cli {
    #[command(subcommand)]
    task: Task,
}

#[derive(Subcommand)]
enum Task {
    /// Prepare the pinned toolchain and platform player
    Setup {
        #[arg(long)]
        offline: bool,
        #[arg(long)]
        from_source: bool,
        /// Enroll a legacy sysroot only against an independently trusted digest
        #[arg(long, conflicts_with = "from_source")]
        adopt_sha256: Option<String>,
        #[arg(long)]
        pyboy: bool,
    },
    /// Check development prerequisites without accessing USB
    Doctor {
        #[arg(long)]
        json: bool,
        #[arg(long)]
        pyboy: bool,
        #[arg(long, conflicts_with = "pyboy")]
        hardware: bool,
    },
    #[command(flatten)]
    Cartridge(cartridge::Action),
    /// Create a standalone project
    New {
        directory: PathBuf,
        #[arg(long)]
        name: Option<String>,
        /// blank, top-down, platformer, camera, dungeon, relay, relay-rules, objects, guards or layers
        #[arg(long, default_value = "top-down")]
        template: String,
    },
    /// Run inspected gameplay scenarios or check every relay door
    Test {
        /// Check door consistency and tests/rules/expectations.json
        #[arg(long, conflicts_with_all = ["pyboy", "compare", "scripts"])]
        rules: bool,
        /// Print the rule check result as JSON
        #[arg(long, requires = "rules")]
        json: bool,
        #[arg(long, conflicts_with = "compare")]
        pyboy: bool,
        #[arg(long)]
        compare: bool,
        scripts: Vec<PathBuf>,
    },
    /// Export a production game, preview, instructions and checksums to a new ZIP
    Export {
        #[arg(default_value = "target/game.zip")]
        output: PathBuf,
    },
    /// Assemble a local source or host archive
    Package {
        directory: PathBuf,
        #[arg(long)]
        source: bool,
        #[arg(long)]
        offline: bool,
    },
    /// Install this checkout or extracted bundle
    Install {
        #[arg(long)]
        prefix: Option<PathBuf>,
        /// Switch a verified RGB installation to this version, keeping the old files
        #[arg(long)]
        upgrade: bool,
    },
    /// Produce a validated production cartridge
    Build,
    #[command(hide = true)]
    Player { rom: PathBuf },
    /// Build and run in RGB Pocket on macOS or PyBoy on Linux
    Play {
        #[arg(long)]
        inspect: bool,
        #[arg(long)]
        pyboy: bool,
    },
    /// Rebuild and restart the player on changes
    Dev {
        #[arg(long)]
        pyboy: bool,
    },
    /// Record a new gameplay test with PNG and state checkpoints
    Record {
        name: String,
        #[arg(long)]
        no_open: bool,
    },
    /// Inspect frames, memory and game state in the RGB Pocket core
    Debug {
        #[arg(long)]
        no_open: bool,
    },
    /// Sample cartridge, memory, sprite and frame timing budgets
    Stats {
        /// Replay a test with inspection enabled instead of sampling idle frames
        #[arg(long, conflicts_with = "frames")]
        scenario: Option<PathBuf>,
        #[arg(long, default_value_t=120,value_parser=clap::value_parser!(u16).range(1..=3600))]
        frames: u16,
        #[arg(long)]
        json: bool,
    },
    /// Edit game rooms, world links and artwork on loopback
    Edit {
        #[arg(long)]
        no_open: bool,
    },
    #[command(hide = true)]
    Launch(launch::Launch),
    #[command(hide = true)]
    StudioWorldVersion,
    #[command(hide = true)]
    StudioAudioVersion,
}
fn execute(task: Task) -> Result<bool> {
    let root = common::root()?;
    match task {
        Task::StudioAudioVersion => println!("1"),
        Task::StudioWorldVersion => println!("3"),
        Task::Setup {
            offline,
            from_source,
            adopt_sha256,
            pyboy,
        } => {
            let pyboy = launch::use_pyboy(pyboy)?;
            setup::setup(&root, offline, from_source, pyboy, adopt_sha256.as_deref())?;
            let ready = toolchain::doctor(&root, pyboy, false)?;
            if ready {
                managed::check(true)?
            }
            return Ok(ready);
        }
        Task::Cartridge(action) => cartridge::execute(action, &root)?,
        Task::Doctor { hardware: true, .. } => return usb::doctor(),
        Task::Doctor { json, pyboy, .. } => {
            return toolchain::doctor(&root, launch::use_pyboy(pyboy)?, json)
        }
        Task::New {
            directory,
            name,
            template,
        } => {
            let dest = std::path::absolute(directory)?;
            ensure!(dest.file_name().is_some(), "missing directory name");
            let name = name.unwrap_or_else(|| project::slug(&dest));
            starter::create(&root, &dest, Some(&name), &template)?;
            launch::entry(&dest)?;
            println!("Created {}. Run rgb dev inside the game.", dest.display());
        }
        Task::Test {
            rules: true, json, ..
        } => return rules::check(json),
        Task::Test {
            rules: false,
            json: _,
            pyboy,
            compare,
            scripts,
        } => scenario::test(scripts, pyboy, compare)?,
        Task::Launch(a) => return a.run(),
        Task::Play { inspect, pyboy } => launch::play(inspect, pyboy)?,
        Task::Dev { pyboy } => launch::watch(pyboy)?,
        Task::Debug { no_open } => editor::start(
            no_open,
            editor::Page::Player(Box::new(studio::Player::new(None)?)),
        )?,
        Task::Record { name, no_open } => editor::start(
            no_open,
            editor::Page::Player(Box::new(studio::Player::new(Some(name))?)),
        )?,
        Task::Stats {
            scenario: Some(script),
            json,
            ..
        } => scenario::stats(script, json)?,
        Task::Stats { frames, json, .. } => {
            studio::report(&project::build(project::Mode::Preview)?, frames, json)?
        }
        Task::Edit { no_open } => editor::serve(no_open)?,
        Task::Export { output } => export::export(&output)?,
        Task::Package {
            directory,
            source,
            offline,
        } => distribution::package(&root, &std::path::absolute(directory)?, source, offline)?,
        Task::Install { prefix, upgrade } => distribution::install(
            &root,
            &std::path::absolute(prefix.unwrap_or(common::home()?.join(".local")))?,
            upgrade,
        )?,
        Task::Player { rom } => player::play(&rom.canonicalize()?)?,
        Task::Build => {
            let rom = project::build(project::Mode::Release)?;
            if let Err(e) = studio::report(&rom, 120, false) {
                eprintln!("Built the cartridge. Performance sampling unavailable: {e}");
            }
        }
    }
    Ok(true)
}
fn main() -> ExitCode {
    match execute(Cli::parse().task) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("RGB error: {e:#}");
            ExitCode::FAILURE
        }
    }
}
