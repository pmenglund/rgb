// SPDX-License-Identifier: MIT
// Appended to the embedded quest harness in the private CLI build only.
// Each request is five bytes (kind, permanent room ID, x, y, input power).
// The game receives no expected outcomes.
#[test]
fn rgb_observe() {
    let requests = include_bytes!("requests.bin");
    let mut doors = std::collections::HashMap::new();
    let mut keepers = Vec::new();
    for (index, request) in requests.chunks_exact(5).enumerate() {
        let [kind, room, x, y, power]: [u8; 5] = request.try_into().unwrap();
        if kind == 1 {
            doors.insert([room, x, y], index);
        } else {
            keepers.push((index, [room, x, y, power, power, 0]));
        }
    }
    let periods = |port: &Port| port.sounds.borrow().iter().map(|s| s.1).collect::<Vec<_>>();
    visit_doors(|key, power, cleared, open, port| {
        if let Some(index) = doors.get(&key) {
            println!(
                "RGB_CASE [{index},{power},{cleared},{open},null,{:?}]",
                periods(port)
            );
        }
    });
    let world = world();
    for (index, saved) in keepers {
        let port = Port::default();
        let (room, power, _, _) = run(&world, &port, saved, &[A]);
        println!(
            "RGB_CASE [{index},{},false,false,[{room},{power}],{:?}]",
            saved[3],
            periods(&port)
        );
    }
}

// In the private harness the CLI enables this adapter only for games with
// the audio SDK. Inspect the accepted branch, never re-run authored rules.
#[cfg(studio_audio)]
fn observe_audio(port: &Port, from: u8, game: &Room) {
    use rgb_game::audio::{cue, Output, Player};
    struct Silent;
    impl Output for Silent {
        fn write(&mut self, _: u16, _: u8) {}
    }
    let data = include_bytes!("../assets/audio.bin");
    // Each rule case starts at a restored checkpoint with no arrival sound.
    // Preserve state within the case. Host time is one tick per sampled input,
    // independent of cartridge timing (checked by the emulator route).
    let mut state = port.audio.borrow_mut();
    let player = state.get_or_insert_with(|| {
        let mut player = Player::NEW;
        let mut base = cue(data, from, 0);
        base.effect = 0;
        player.dispatch(data, Default::default(), Some(base), 0, &mut Silent);
        player
    });
    if game.audio_event < 2 {
        if game.audio_event == 1 {
            *player = Player::NEW;
            player.dispatch(
                data,
                Default::default(),
                Some(cue(data, game.id, 0)),
                0,
                &mut Silent,
            );
        }
        player.tick(data, &mut Silent);
        return;
    }
    let crossing = from != game.id;
    let object = cue(data, from, game.audio_event);
    let arrival = crossing.then(|| cue(data, game.id, 0));
    let departure = if crossing {
        cue(data, from, 1).effect
    } else {
        0
    };
    let selected = player.dispatch(data, object, arrival, departure, &mut Silent);
    let mut channels = 0;
    if selected != 0 {
        let start = selected as usize;
        let mut step = start + 1;
        while data[step] != 0 {
            let ch = data[step + 1];
            if ch < 4 && (data[step + 2] | data[step + 3]) != 0 {
                channels |= 1u16 << ch;
            }
            step += 4;
        }
        // Legacy expectations explicitly request a pulse period. Report wave
        // and noise via the independent event identity and channel mask.
        let at = usize::from(u16::from_le_bytes([data[start + 3], data[start + 4]]));
        if at > 0 && data[start + 2] < 2 {
            let period = u16::from_le_bytes([data[at + 3], data[at + 4] & 7]);
            port.sounds
                .borrow_mut()
                .push((port.update.get(), period, data[at + 2]));
        }
    }
    // One record per distinct observed outcome, bounded by the placement count.
    static SEEN: std::sync::Mutex<std::collections::BTreeSet<[u16; 11]>> =
        std::sync::Mutex::new(std::collections::BTreeSet::new());
    let row = [
        from as u16,
        game.audio_event as u16,
        game.id as u16,
        player.track,
        selected,
        port.update.get(),
        channels,
        player.ticks,
        object.effect,
        arrival.map_or(0, |c| c.effect),
        departure,
    ];
    player.tick(data, &mut Silent);
    if SEEN.lock().unwrap().insert(row) {
        println!("RGB_AUDIO {row:?}");
    }
}
