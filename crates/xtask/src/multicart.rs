use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const USAGE: &str = "cargo xtask multicart [--play] [--inspect] [--save] <game> <game> [game] (choose distinct IDs from lost-raven, pressure-plate, lantern-room)";
pub const VERIFY_PLAY_USAGE: &str = "cargo xtask verify-multicart-play --door|--raven";

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Game {
    Raven,
    Plate,
    Lantern,
}

impl AsRef<std::ffi::OsStr> for Game {
    fn as_ref(&self) -> &std::ffi::OsStr {
        match self {
            Game::Raven => "lost-raven",
            Game::Plate => "pressure-plate",
            Game::Lantern => "lantern-room",
        }
        .as_ref()
    }
}

#[derive(Default)]
pub(super) struct Options {
    pub games: Vec<Game>,
    pub play: bool,
    pub inspect: bool,
    pub save: bool,
}

pub(super) fn parse(args: impl Iterator<Item = String>) -> Option<Options> {
    let mut options = Options::default();
    for arg in args {
        let game = match arg.as_str() {
            "--play" if !options.play => {
                options.play = true;
                continue;
            }
            "--inspect" if !options.inspect => {
                options.inspect = true;
                continue;
            }
            "--save" if !options.save => {
                options.save = true;
                continue;
            }
            "lost-raven" => Game::Raven,
            "pressure-plate" => Game::Plate,
            "lantern-room" => Game::Lantern,
            _ => return None,
        };
        if options.games.contains(&game) {
            return None;
        }
        options.games.push(game);
    }
    (options.games.len() >= 2).then_some(options)
}

pub(super) fn play_scenario(mut args: impl Iterator<Item = String>) -> Option<String> {
    match (args.next().as_deref(), args.next()) {
        (Some(scenario @ ("--door" | "--raven")), None) => Some(scenario.to_owned()),
        _ => None,
    }
}

pub(super) fn launch_directory(root: &Path) -> io::Result<PathBuf> {
    let base = root.join("target/multicart/launch");
    fs::create_dir_all(&base)?;
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    // Atomic creation also covers reuse of a previous process ID.
    for attempt in 0..1024 {
        let path = base.join(format!("{}-{attempt}", std::process::id()));
        match builder.create(&path) {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        format!(
            "Could not reserve a launch directory under {}",
            base.display()
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_ordered_distinct_game_ids() {
        let ids = ["lost-raven", "pressure-plate", "lantern-room"];
        for sequence in [
            "",
            ids[0],
            "lost-raven lost-raven",
            "lost-raven ../pressure-plate",
            "lost-raven pressure-plate verify",
            "a b",
            "lost-raven pressure-plate lantern-room abc",
            "--inspect --inspect lost-raven pressure-plate",
            "--play --play lost-raven pressure-plate",
            "--save --save lost-raven pressure-plate",
            "--unknown lost-raven pressure-plate",
            "--inspect --save lost-raven",
        ] {
            assert!(parse(sequence.split_whitespace().map(String::from)).is_none());
        }
        for first in ids {
            for second in ids {
                if first == second {
                    continue;
                }
                let third = ids.iter().find(|s| **s != first && **s != second).unwrap();
                for order in [vec![first, second], vec![first, second, *third]] {
                    let parsed = parse(order.iter().copied().map(String::from)).unwrap();
                    assert!(parsed
                        .games
                        .iter()
                        .map(AsRef::as_ref)
                        .eq(order.iter().map(std::ffi::OsStr::new)));
                }
            }
        }
    }

    #[test]
    fn profiles_and_scenarios() {
        let options = parse(
            "lantern-room --play --inspect pressure-plate --save"
                .split_whitespace()
                .map(String::from),
        )
        .unwrap();
        assert!(options.play && options.inspect && options.save);
        assert!(options.games == [Game::Lantern, Game::Plate]);
        for scenario in ["--door", "--raven"] {
            assert_eq!(
                play_scenario([scenario.to_owned()].into_iter()).as_deref(),
                Some(scenario)
            );
        }
        for invalid in ["", "--door --raven", "--door --door", "--inspect", "door"] {
            assert!(play_scenario(invalid.split_whitespace().map(String::from)).is_none());
        }
    }
}
