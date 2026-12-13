pub const USAGE: &str = "cargo xtask multicart <game> <game> [game] (choose distinct IDs from lost-raven, pressure-plate, lantern-room)";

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

pub(super) fn parse(args: impl Iterator<Item = String>) -> Option<Vec<Game>> {
    let mut games = Vec::new();
    for arg in args {
        let game = match arg.as_str() {
            "lost-raven" => Game::Raven,
            "pressure-plate" => Game::Plate,
            "lantern-room" => Game::Lantern,
            _ => return None,
        };
        if games.contains(&game) {
            return None;
        }
        games.push(game);
    }
    (games.len() >= 2).then_some(games)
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
                        .iter()
                        .map(AsRef::as_ref)
                        .eq(order.iter().map(std::ffi::OsStr::new)));
                }
            }
        }
    }
}
