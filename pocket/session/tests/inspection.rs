use rgb_pocket_session::*;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

fn fixture(root: &Path, name: &str) -> (Vec<u8>, Vec<u8>) {
    let rom = fs::read(root.join(format!("{name}.gb"))).unwrap();
    let descriptor = fs::read(root.join(format!("{name}.inspect.json"))).unwrap();
    let manifest: Vec<Value> =
        serde_json::from_slice(&fs::read(root.join("manifest.json")).unwrap()).unwrap();
    let record = manifest.iter().find(|r| r["role"] == name).unwrap();
    assert_eq!(record["rom_sha256"], digest(&rom));
    assert_eq!(record["descriptor_sha256"], digest(&descriptor));
    (rom, descriptor)
}

#[test]
#[ignore = "needs generated inspection builds"]
fn transition() {
    let root = PathBuf::from(std::env::var_os("RGB_POCKET_FIXTURES").unwrap()).join("inspection");
    let out = PathBuf::from(std::env::var_os("RGB_INSPECT_EVIDENCE").unwrap());
    let (rom, descriptor) = fixture(&root, "named");
    let (other, _) = fixture(&root, "faulty");
    for (bytes, layout, reason) in [
        (rom.clone(), None, "missing_descriptor"),
        (other, Some(descriptor.clone()), "digest_mismatch"),
        (rom, Some(vec![b'{']), "invalid_layout"),
    ] {
        let session = Session::open(bytes, layout, 10).unwrap();
        let c = session.connect(true).unwrap();
        let i = c.status().unwrap().identity;
        let cap = c.step(Request::new(&i, "first")).unwrap();
        assert_eq!(cap.snapshot.game, Game::unavailable(reason));
        assert_eq!(cap.snapshot.read(0xff40, 1).unwrap().len(), 1);
    }
    let ordinary = fs::read(root.parent().unwrap().join("pressure-plate.gb")).unwrap();
    let layout: Value = serde_json::from_slice(&descriptor).unwrap();
    let base = layout["address"].as_u64().unwrap() as u16;
    let mut machine = rgb_emulator::Machine::load(ordinary, rgb_emulator::DMG_ENTRY).unwrap();
    assert!(machine.watch_wram(base, 11));
    for n in 1..=53 {
        machine
            .advance(
                if n == 6 {
                    1
                } else if n == 14 {
                    8
                } else {
                    0
                },
                STEP_BUDGET,
                || false,
            )
            .unwrap();
        let writes = machine.take_writes();
        assert!(
            !writes.overflow
                && writes
                    .events
                    .iter()
                    .all(|w| w.address != base || !matches!(w.value, 0xa0 | 0xa1))
        );
        if n > 1 {
            assert!(
                writes.events.is_empty(),
                "unexpected storage use on ordinary frame {n}"
            );
        }
    }
    for name in ["named", "faulty", "extended"] {
        let (rom, descriptor) = fixture(&root, name);
        let session = Session::open(rom.clone(), Some(descriptor.clone()), 10).unwrap();
        let c = session.connect(true).unwrap();
        let i = c.status().unwrap().identity;
        let mut rows = vec![];
        let mut saved: Vec<Arc<Snapshot>> = vec![];
        let mut ready = None;
        for n in 1..=80 {
            let tick = ready.map_or(0, |first| n - first);
            let mask = match tick {
                4..=8 => 1,
                12..=16 => 8,
                20..=24 => 4,
                28..=32 | 36..=40 | 44..=48 => 1,
                _ => 0,
            };
            c.set_buttons(Request::new(&i, format!("mask-{n}")), mask)
                .unwrap();
            let cap = c.step(Request::new(&i, format!("step-{n}"))).unwrap();
            let s = &cap.snapshot;
            if ready.is_none() && s.read(0x9909, 1).unwrap() == [8] {
                ready = Some(n);
            }
            let writes=s.writes.events.iter().map(|w|json!({"cycle":w.cycle,"frame":w.frame,"mode":w.mode,"line":w.line,"address":w.address,"byte":w.value})).collect::<Vec<_>>();
            let row = json!({"frame":s.frame,"cycle":s.cycle,"tick":tick,"mask":mask,"game":s.game,"rgb":s.rgb_sha256,"writes":writes});

            rows.push(row.clone());
            if ready.is_some() {
                assert!(!s.writes.overflow);
                let Game::Available {
                    objects,
                    game_update,
                    schema,
                    ..
                } = &s.game
                else {
                    panic!("{name} {row}")
                };
                assert_eq!((*schema, *game_update), (2, tick as u16));
                if name == "extended" {
                    assert_eq!(objects["clock"]["tick"], Field::U16le(*game_update));
                }
                fs::write(out.join(format!("{name}-{tick}.png")), s.png().unwrap()).unwrap();
                saved.push(s.clone());
            }
            c.release(&cap.id).unwrap();
            if tick == 51 {
                break;
            }
        }
        fs::write(
            out.join(format!("{name}.json")),
            serde_json::to_vec_pretty(&rows).unwrap(),
        )
        .unwrap();
        assert_eq!(saved.len(), 52);
        assert_eq!(inspect_pictures(&saved), name == "faulty");
        let mut selected = vec![];
        // Replay ends at the last exported checkpoint. Include the far side
        // of the doorway so retrospective reads exercise the whole route.
        for tick in [13, 14, 51] {
            let frame = &saved[tick];
            let old = c.capture(&i.run_id, Some(frame.frame)).unwrap();
            assert_eq!(frame.game, old.snapshot.game);
            assert_eq!(frame.pixels, old.snapshot.pixels);
            c.release(&old.id).unwrap();
            selected.push(old);
        }
        let bundle = out.join(name);
        let replay = replay::export(&c, &bundle, &selected).unwrap();
        let playback = Session::open(rom.clone(), Some(descriptor.clone()), 10).unwrap();
        let observer = playback.connect(false).unwrap();
        let end = replay
            .drive(
                replay.controller(&playback).unwrap(),
                false,
                &bundle,
                Arc::default(),
                |_| {},
            )
            .unwrap();
        assert_eq!(end.frame, saved[51].frame);
        let run = &end.identity.run_id;
        let history = observer
            .history(run, saved[0].frame, end.frame, PAGE_LIMIT)
            .unwrap();
        assert_eq!(history.frames.len(), saved.len());
        for (row, stepped) in history.frames.iter().zip(&saved) {
            assert_eq!((row.frame, row.cycle), (stepped.frame, stepped.cycle));
            assert_eq!(row.game, stepped.game);
        }
        for stepped in &saved[13..=14] {
            let old = observer.capture(run, Some(stepped.frame)).unwrap();
            assert_eq!(old.snapshot.cpu, stepped.cpu);
            assert_eq!(old.snapshot.pixels, stepped.pixels);
            assert_eq!(old.snapshot.game, stepped.game);
            observer.release(&old.id).unwrap();
        }
        let without_history = replay
            .play(rom, Some(descriptor), 0, false, &bundle, |_| {})
            .unwrap();
        assert_eq!(
            (without_history.frame, without_history.cycle),
            (end.frame, end.cycle)
        );
    }
}

fn reference(bytes: &[u8]) -> Vec<u8> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .unwrap();
    let mut rgb = vec![0; 160 * 144 * 3];
    let info = reader.next_frame(&mut rgb).unwrap();
    assert_eq!(info.buffer_size(), rgb.len());
    rgb
}

// Determine the appearance without using a fixture role. Compare every
// channel outside the aperture before separately classifying the door.
fn inspect_pictures(frames: &[Arc<Snapshot>]) -> bool {
    let open = reference(include_bytes!(
        "../../../docs/journal/P05/control/on-plate.png"
    ));
    let closed = reference(include_bytes!(
        "../../../docs/journal/P05/skipped-redraw/on-plate.png"
    ));
    let checks: Value =
        serde_json::from_str(include_str!("../../../docs/journal/P02/replay.json")).unwrap();
    let aperture = |i: usize| (64..72).contains(&(i / 160)) && (72..80).contains(&(i % 160));
    let barred = frames[14].pixels.as_ref() == closed;
    assert!(barred || frames[14].pixels.as_ref() == open);
    assert_ne!(open, closed);
    for (tick, s) in frames.iter().enumerate() {
        let index = match tick {
            0..=5 => 0,
            6..=13 => 1,
            14..=21 => 5,
            22..=29 => 6,
            30..=37 => 7,
            38..=45 => 8,
            _ => 9,
        };
        let expected = &checks["checks"][index];
        let Game::Available { objects, .. } = &s.game else {
            panic!("missing publication at {tick}")
        };
        for (n, key) in ["x", "y"].iter().enumerate() {
            assert_eq!(
                objects["player"][*key],
                Field::U8(expected["player"][n].as_u64().unwrap() as u8)
            );
        }
        let opened = expected["door_open"].as_bool().unwrap();
        assert_eq!(objects["door"]["open"], Field::Bool(opened));
        let mut gray = Vec::with_capacity(160 * 144);
        for (i, rgb) in s.pixels.as_chunks::<3>().0.iter().enumerate() {
            assert_eq!(rgb, &[rgb[0]; 3]);
            if aperture(i) && index != 8 {
                let reference = if !opened || (barred && tick < 38) {
                    &closed
                } else {
                    &open
                };
                assert_eq!(rgb, &reference[i * 3..i * 3 + 3], "door at tick {tick}");
                gray.push(if opened { open[3 * i] } else { closed[3 * i] });
            } else {
                gray.push(rgb[0]);
            }
        }
        assert_eq!(
            digest(&gray),
            expected["screen_sha256"],
            "outside door at tick {tick}"
        );
    }
    barred
}
