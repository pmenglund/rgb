use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=RGB_MULTICART_GAMES");
    let ids = env::var("RGB_MULTICART_GAMES").expect("build with cargo xtask multicart");
    let games: Vec<_> = ids.split(',').collect();
    assert!((2..=3).contains(&games.len()));
    let mut entries = Vec::new();
    for (i, id) in games.iter().enumerate() {
        assert!(!games[..i].contains(id), "duplicate game");
        let (name, entry) = match *id {
            "lost-raven" => ("THE LOST RAVEN", "lost_raven"),
            "pressure-plate" => ("PRESSURE PLATE", "pressure_plate"),
            "lantern-room" => ("LANTERN ROOM", "lantern_room"),
            _ => panic!("unknown game"),
        };
        entries.push(format!("Game {{ name: b\"{name}\", run: {entry}::run }}"));
    }
    for id in ["lost-raven", "pressure-plate", "lantern-room"] {
        let key = format!("CARGO_FEATURE_{}", id.to_uppercase().replace('-', "_"));
        assert_eq!(env::var_os(key).is_some(), games.contains(&id));
    }
    let ids: Vec<_> = games
        .iter()
        .map(|id| match *id {
            "lost-raven" => "GameId::Raven",
            "pressure-plate" => "GameId::Plate",
            "lantern-room" => "GameId::Lantern",
            _ => unreachable!(),
        })
        .collect();
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(
        out.join("ids.rs"),
        format!("const IDS: [GameId; {}] = [{}];", ids.len(), ids.join(",")),
    )
    .unwrap();
    fs::write(
        out.join("games.rs"),
        format!(
            "#[no_mangle] static GAMES: [Game; {}] = [{}];",
            games.len(),
            entries.join(",")
        ),
    )
    .unwrap();
}
