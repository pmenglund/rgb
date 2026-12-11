use rgb_emulator::{FRAME_CYCLES, StopReason};
use rgb_pocket_session::{replay::*, *};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

fn program(code: &[u8]) -> Vec<u8> {
    let mut rom = vec![0; 32768];
    rom[0x100..0x100 + code.len()].copy_from_slice(code);
    rom[0x14d] = 0xe7;
    rom
}
fn setup(seconds: u32) -> (Session, Client, Arc<Identity>) {
    let session = Session::open(program(&[0x18, 0xfe]), None, seconds).unwrap();
    let c = session.connect(true).unwrap();
    let s = c.status().unwrap();
    assert!(!s.running);
    assert_eq!((s.frame, s.cycle, s.buttons, s.queued), (0, 0, 0, 0));
    (session, c, s.identity)
}
fn take(c: &Client, i: &Identity, id: usize) -> Capture {
    let a = c.step(Request::new(i, id.to_string())).unwrap();
    c.release(&a.id).unwrap();
    a
}

#[test]
fn control_is_serialized_and_retries_cannot_advance_twice() {
    let (session, c, i) = setup(10);
    let req = |op| Request::new(&i, op);
    assert_eq!(c.capture(&i.run_id, None).unwrap_err(), Error::NotReady);
    let observer = session.connect(false).unwrap();
    assert_eq!(observer.step(req("a")).unwrap_err(), Error::Forbidden);
    assert!(matches!(session.connect(true), Err(Error::Forbidden)));
    let mut wrong = req("a");
    wrong.session = "wrong".into();
    assert_eq!(c.step(wrong).unwrap_err(), Error::WrongSession);
    let ack = c.set_buttons(req("held"), 0x81).unwrap();
    assert_eq!((ack.buttons, ack.queued), (0, 0x81));
    let a = c.step(req("a")).unwrap();
    assert_eq!(c.step(req("a")).unwrap().id, a.id);
    assert_eq!(
        c.set_buttons(req("a"), 0).unwrap_err(),
        Error::DuplicateRequest
    );
    assert_eq!(c.set_buttons(req("held"), 0x81).unwrap(), ack);
    assert_eq!(a.snapshot.frame, 1);
    let b = c.step(req("b")).unwrap();
    assert_eq!(
        (a.snapshot.cpu.buttons, b.snapshot.cpu.buttons),
        (0x81, 0x81)
    );
    assert!(Arc::ptr_eq(&a.snapshot.pixels, &b.snapshot.pixels));
    assert_eq!(a.snapshot.read(0xff00, 1).unwrap(), [0xc6]);
    c.set_buttons(req("release"), 0).unwrap();
    let d = c.step(req("d")).unwrap();
    assert_eq!(d.snapshot.cpu.buttons, 0);
    assert_eq!(a.snapshot.read(0xff00, 1).unwrap(), [0xc6]);
    assert_eq!(d.snapshot.read(0xff00, 1).unwrap(), [0xcf]);
    for (start, len) in [(0, 0), (0, 4097), (0xffff, 2)] {
        assert_eq!(a.snapshot.read(start, len), Err(Error::InvalidRange));
    }
    assert!(matches!(
        a.snapshot.read(0x9fff, 2),
        Err(Error::Unavailable(_))
    ));
    assert_eq!(a.snapshot.read(0x3fff, 2).unwrap(), [0, 0]);
    let first = c.inputs(&i.run_id, 0, 1).unwrap();
    assert_eq!(
        first.inputs,
        [Input {
            boundary: 0,
            cycle: 0,
            buttons: 0x81
        }]
    );
    let second = c
        .inputs(&i.run_id, first.last_cycle.unwrap() + 1, 1)
        .unwrap();
    assert_eq!(
        second.inputs,
        [Input {
            boundary: 2,
            cycle: 2 * FRAME_CYCLES,
            buttons: 0
        }]
    );
    let mut decoder = png::Decoder::new(std::io::Cursor::new(a.snapshot.png().unwrap()))
        .read_info()
        .unwrap();
    let mut buffer = vec![0; decoder.output_buffer_size().unwrap()];
    decoder.next_frame(&mut buffer).unwrap();
    assert_eq!(buffer.as_slice(), a.snapshot.pixels.as_ref());
    assert_eq!(observer.pinned(&a.id).unwrap_err(), Error::CaptureExpired);
    let new = c.reset(req("reset")).unwrap();
    assert_ne!(new.identity.run_id, i.run_id);
    assert_eq!(new.cycle, 0);
    assert_eq!(c.pinned(&a.id).unwrap_err(), Error::CaptureExpired);
    assert_eq!(c.step(req("stale")).unwrap_err(), Error::StaleRun);
    assert_eq!(
        c.capture(&new.identity.run_id, None).unwrap_err(),
        Error::NotReady
    );
}

#[test]
fn eviction_does_not_break_pins_and_full_pins_reject_before_stepping() {
    let (_, c, i) = setup(0);
    let saved = c.step(Request::new(&i, "first")).unwrap();
    for n in 1..PIN_LIMIT {
        c.step(Request::new(&i, n.to_string())).unwrap();
    }
    let before = c.status().unwrap();
    assert_eq!(
        c.step(Request::new(&i, "overflow")).unwrap_err(),
        Error::PinLimit
    );
    assert_eq!(c.status().unwrap(), before);
    assert_eq!(c.pinned(&saved.id).unwrap().frame, 1);
    c.release(&saved.id).unwrap();
    assert_eq!(c.pinned(&saved.id).unwrap_err(), Error::CaptureExpired);
    assert_eq!(
        c.capture(&i.run_id, Some(1)).unwrap_err(),
        Error::FrameEvicted {
            earliest: 8,
            latest: 8
        }
    );
    let history = c.history(&i.run_id, 1, u64::MAX, 64).unwrap();
    assert_eq!(
        (history.earliest, history.latest, history.frames.len()),
        (8, 8, 1)
    );
    assert_eq!(c.step(Request::new(&i, "retry")).unwrap().snapshot.frame, 9);
}

#[test]
fn historical_pictures_survive_repeated_frames_pin_release_and_eviction() {
    // Change the background palette with the joypad, leaving the tile map alone.
    let rom = program(&[0xf0, 0x00, 0xe0, 0x47, 0x18, 0xfa]);
    let session = Session::open(rom, None, 1).unwrap();
    let c = session.connect(true).unwrap();
    let i = c.status().unwrap().identity;
    let first = c.step(Request::new(&i, "first")).unwrap();
    let repeated = take(&c, &i, 2);
    assert_eq!(first.snapshot.pixels, repeated.snapshot.pixels);
    c.set_buttons(Request::new(&i, "change"), 1).unwrap();
    take(&c, &i, 3);
    let changed = take(&c, &i, 4);
    assert_ne!(first.snapshot.pixels, changed.snapshot.pixels);
    let old = c.capture(&i.run_id, Some(2)).unwrap();
    assert_eq!(old.snapshot.pixels, first.snapshot.pixels);
    assert_eq!(
        old.snapshot.png().unwrap(),
        repeated.snapshot.png().unwrap()
    );
    assert_eq!(old.snapshot.cpu, repeated.snapshot.cpu);
    c.release(&first.id).unwrap();
    for n in 5..=68 {
        take(&c, &i, n);
    }
    assert!(matches!(
        c.capture(&i.run_id, Some(2)),
        Err(Error::FrameEvicted { .. })
    ));
    assert_eq!(c.pinned(&old.id).unwrap().pixels, first.snapshot.pixels);
    assert_eq!(
        c.capture(&i.run_id, Some(12)).unwrap().snapshot.pixels,
        changed.snapshot.pixels
    );
}

#[test]
fn raw_history_bands_preserve_both_live_and_archived_pins_after_eviction() {
    // Fill tile zero with alternating gray and white pixels. Every band
    // would expand under run encoding, so the archive must keep it raw.
    let rom = program(&[
        0xaf, 0xe0, 0x40, 0x21, 0, 0x80, 0x06, 8, 0x3e, 0xaa, 0x22, 0xaf, 0x22, 0x05, 0x20, 0xf8,
        0x3e, 0xe4, 0xe0, 0x47, 0x3e, 0x91, 0xe0, 0x40, 0x18, 0xfe,
    ]);
    let session = Session::open(rom, None, 1).unwrap();
    let c = session.connect(true).unwrap();
    let i = c.status().unwrap().identity;
    let first = c.step(Request::new(&i, "first")).unwrap();
    let expected = [170, 170, 170, 255, 255, 255].repeat(160 * 144 / 2);
    assert_eq!(&*first.snapshot.pixels, expected);
    take(&c, &i, 2);
    let archived = c.capture(&i.run_id, Some(1)).unwrap();
    for n in 3..=65 {
        take(&c, &i, n);
    }
    assert!(matches!(
        c.capture(&i.run_id, Some(1)),
        Err(Error::FrameEvicted { .. })
    ));
    for pin in [first, archived] {
        let held = c.pinned(&pin.id).unwrap();
        assert_eq!(&*held.pixels, expected);
        assert_eq!(held.rgb_sha256, digest(&expected));
        c.release(&pin.id).unwrap();
    }
}

#[test]
fn pause_concurrent_readers_and_eviction_during_paging() {
    let (session, c, i) = setup(1);
    for n in 0..4 {
        take(&c, &i, n);
    }
    let page = c.history(&i.run_id, 1, 100, 2).unwrap();
    assert_eq!(page.frames[1].frame, 2);
    let reader = session.connect(false).unwrap();
    let pin = reader.capture(&i.run_id, Some(2)).unwrap();
    c.resume(Request::new(&i, "run")).unwrap();
    assert_eq!(
        c.step(Request::new(&i, "invalid")).unwrap_err(),
        Error::InvalidTransition
    );
    thread::scope(|scope| {
        for _ in 0..3 {
            scope.spawn(|| {
                let reader = session.connect(false).unwrap();
                for _ in 0..6 {
                    let a = reader.capture(&i.run_id, None).unwrap();
                    assert_eq!(a.snapshot.frame * FRAME_CYCLES, a.snapshot.cycle);
                    assert_eq!(digest(&a.snapshot.pixels), a.snapshot.rgb_sha256);
                    reader.release(&a.id).unwrap();
                }
            });
        }
    });
    let deadline = Instant::now() + Duration::from_secs(3);
    while c.status().unwrap().frame < 6 {
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(2));
    }
    let paused = c.pause(Request::new(&i, "pause")).unwrap();
    thread::sleep(Duration::from_millis(25));
    assert_eq!(paused, c.status().unwrap());
    for n in 10..80 {
        take(&c, &i, n);
    }
    let next = c.history(&i.run_id, 3, u64::MAX, 2).unwrap();
    assert!(next.earliest > 3);
    assert_eq!(next.frames[0].frame, next.earliest);
    assert_eq!(next.latest - next.earliest, CLOCK / FRAME_CYCLES);
    assert_eq!(reader.pinned(&pin.id).unwrap().frame, 2);
    reader.revoke().unwrap();
    assert_eq!(reader.pinned(&pin.id).unwrap_err(), Error::CaptureExpired);
}

#[test]
fn lcd_off_reports_partial_progress_and_resumes_at_the_exact_cycle() {
    let session = Session::open(
        program(&[
            0xaf, 0xe0, 0x40, 0xf0, 0, 0xe6, 1, 0x20, 0xfa, 0x3e, 0x91, 0xe0, 0x40, 0x18, 0xfe,
        ]),
        None,
        10,
    )
    .unwrap();
    let c = session.connect(true).unwrap();
    let i = c.status().unwrap().identity;
    let req = |op| Request::new(&i, op);
    let err = c.step_with(req("off"), 4000, Arc::default()).unwrap_err();
    assert!(matches!(
        err,
        Error::Interrupted {
            reason: StopReason::NoCompletedFrame,
            elapsed: 4000,
            ..
        }
    ));
    let s = c.status().unwrap();
    assert!(!s.running && !s.display_enabled && s.frame == 0 && s.cycle == 4000);
    let cancel = Arc::new(AtomicBool::new(true));
    assert!(matches!(
        c.step_with(req("cancel"), 4000, cancel.clone()),
        Err(Error::Interrupted {
            reason: StopReason::Cancelled,
            elapsed: 0,
            ..
        })
    ));
    assert_eq!(s, c.status().unwrap());
    cancel.store(false, Ordering::Release);
    c.set_buttons(req("input"), 1).unwrap();
    let a = c.step_with(req("on"), 2 * FRAME_CYCLES, cancel).unwrap();
    assert_eq!(a.snapshot.frame, 1);
    assert_eq!(
        c.inputs(&i.run_id, 1, 1).unwrap().inputs,
        [Input {
            boundary: 0,
            cycle: 4000,
            buttons: 1
        }]
    );
}

#[test]
fn running_with_lcd_off_still_accepts_pause_and_buttons() {
    let session = Session::open(program(&[0xaf, 0xe0, 0x40, 0x18, 0xfe]), None, 10).unwrap();
    let c = session.connect(true).unwrap();
    let i = c.status().unwrap().identity;
    let req = |op| Request::new(&i, op);
    c.resume(req("run")).unwrap();
    c.set_buttons(req("hold"), 1).unwrap();
    let timeout = Instant::now() + Duration::from_secs(3);
    while c.status().unwrap().buttons != 1 {
        assert!(Instant::now() < timeout);
        thread::sleep(Duration::from_millis(2));
    }
    let s = c.pause(req("pause")).unwrap();
    assert!(!s.display_enabled && !s.running && s.frame == 0);
    assert!(c.inputs(&i.run_id, 0, 10).unwrap().last_cycle.unwrap() > 0);
    c.revoke().unwrap();
    let other = session.connect(true).unwrap();
    assert_eq!(other.status().unwrap().queued, 0);
    assert_eq!(other.step(req("run")).unwrap_err(), Error::DuplicateRequest);
}

#[cfg(target_os = "linux")]
fn rss_kib() -> u64 {
    fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
        .find_map(|line| {
            line.strip_prefix("VmRSS:")
                .and_then(|s| s.split_whitespace().next()?.parse().ok())
        })
        .unwrap()
}

#[cfg(not(target_os = "linux"))]
fn rss_kib() -> u64 {
    let output = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout)
        .unwrap()
        .trim()
        .parse()
        .unwrap()
}

fn production(dir: &Path, role: &str, rom: Vec<u8>) {
    let session = Session::open(rom.clone(), None, 10).unwrap();
    let c = session.connect(true).unwrap();
    let i = c.status().unwrap().identity;
    let mut saved = vec![];
    for (n, mask) in [0, 0, 0, 0, 1, 1, 0, 0, 8, 0, 0, 0].into_iter().enumerate() {
        c.set_buttons(Request::new(&i, format!("pad-{n}")), mask)
            .unwrap();
        saved.push(take(&c, &i, n));
    }
    let dir = dir.join(role);
    export(&c, &dir, &saved).unwrap();
    let replay = Replay::load(&dir).unwrap();
    for seconds in [0, 10] {
        for paced in [true, false] {
            let mut calls = 0;
            replay
                .play(rom.clone(), None, seconds, paced, &dir, |cap| {
                    assert_eq!(cap.snapshot.pixels, saved[calls].snapshot.pixels);
                    calls += 1;
                })
                .unwrap();
            assert_eq!(calls, saved.len());
        }
    }
    for k in 0..3 {
        let mut bad = replay.clone();
        match k {
            0 => bad.profile.rom_sha256.push('0'),
            1 => bad.profile.descriptor_sha256 = Some("a".repeat(64)),
            _ => bad.profile.startup_profile.push('x'),
        }
        assert!(matches!(
            bad.play(rom.clone(), None, 0, false, &dir, |_| panic!()),
            Err(ReplayError::Invalid(_))
        ));
    }
    let mut trailing = replay.clone();
    let last = trailing.checkpoints.last().unwrap();
    trailing.inputs.push(Input {
        cycle: last.cycle,
        boundary: last.frame,
        buttons: 255,
    });
    assert!(matches!(
        trailing.play(rom.clone(), None, 0, false, &dir, |_| panic!()),
        Err(ReplayError::Invalid(_))
    ));
    let mut bad = replay;
    bad.inputs[1].buttons = 2;
    match bad.play(rom, None, 0, false, &dir, |_| {}).unwrap_err() {
        ref error @ ReplayError::Diverged {
            frame,
            ref expected,
            ref actual,
        } => {
            assert_eq!(frame, 5);
            assert_ne!(expected, actual);
            let path = dir.join("divergence.json");
            error.save_difference(&path).unwrap();
            let saved: serde_json::Value =
                serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            assert_eq!(
                saved,
                serde_json::json!({"frame":frame,"expected":expected,"actual":actual})
            );
            assert_eq!(
                error.save_difference(&path).unwrap_err().kind(),
                std::io::ErrorKind::AlreadyExists
            );
            let link = dir.join("linked.json");
            std::os::unix::fs::symlink(&path, &link).unwrap();
            assert_eq!(
                error.save_difference(&link).unwrap_err().kind(),
                std::io::ErrorKind::AlreadyExists
            );
            fs::remove_file(link).unwrap();
        }
        e => panic!("{e:?}"),
    }
}

#[test]
#[ignore = "requires both verified production ROMs via cargo xtask verify-pocket-session"]
fn production_session() {
    let dir = PathBuf::from(std::env::var_os("RGB_SESSION_EVIDENCE").unwrap());
    let fixtures = PathBuf::from(std::env::var_os("RGB_POCKET_FIXTURES").unwrap());
    for role in ["lantern-room", "pressure-plate"] {
        production(
            &dir,
            role,
            fs::read(fixtures.join(format!("{role}.gb"))).unwrap(),
        );
    }
    verify_paging(&dir);
    verify_selected_export(&dir);
    verify_handoff(&dir);
    verify_color(&dir);
    let rom = fs::read(fixtures.join("lantern-room.gb")).unwrap();
    let session = Session::open(rom, None, 10).unwrap();
    let c = session.connect(true).unwrap();
    let i = c.status().unwrap().identity;
    let mut samples = vec![];
    for n in 1..=1300 {
        take(&c, &i, n);
        if [1, 300, 600, 900, 1300].contains(&n) {
            let s = c.status().unwrap();
            let retained = s.frame - s.earliest.unwrap() + 1;
            assert!(retained <= CLOCK * 10 / FRAME_CYCLES + 1);
            if n >= 600 {
                assert_eq!(retained, CLOCK * 10 / FRAME_CYCLES + 1);
            }
            samples
                .push(serde_json::json!({"frame":s.frame,"retained":retained,"rss_kib":rss_kib()}));
        }
    }
    fs::write(
        dir.join("memory.json"),
        serde_json::to_vec_pretty(&samples).unwrap(),
    )
    .unwrap();
    println!(
        "Verified paced and accelerated production replays, identity rejection and divergence at frame 5. Memory samples {samples:?}"
    );
}

fn verify_selected_export(root: &Path) {
    let (_, c, i) = setup(10);
    let first = take(&c, &i, 1);
    c.set_buttons(Request::new(&i, "right"), 1).unwrap();
    let second = take(&c, &i, 2);
    c.set_buttons(Request::new(&i, "release"), 0).unwrap();
    take(&c, &i, 3);
    let before = c.status().unwrap();
    let dir = root.join("selected");
    let link = root.join("selected-link");
    std::os::unix::fs::symlink(&dir, &link).unwrap();
    let selected = [first, second];
    assert!(matches!(
        export_digest(&c, &link, &selected),
        Err(ReplayError::Io(_))
    ));
    assert!(!dir.exists());
    fs::remove_file(link).unwrap();
    let replay = export_digest(&c, &dir, &selected).unwrap();
    assert_eq!(c.status().unwrap(), before);
    assert_eq!(replay.inputs.len(), 2);
    assert_eq!(replay.inputs[1].buttons, 1);
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 5);
    for cap in selected {
        let frame = cap.snapshot.frame;
        let path = dir.join(format!("frame-{frame}.json"));
        let observation: serde_json::Value =
            serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert!(observation["machine"].get("mapped_memory").is_none());
        assert!(observation["machine"]["memory_sha256"].is_string());
    }
    let end = Replay::load(&dir)
        .unwrap()
        .play(program(&[0x18, 0xfe]), None, 0, false, &dir, |_| {})
        .unwrap();
    assert_eq!(end.frame, 2);
}

// Continuously copy the active-low joypad lines to WRAM. An old capture must
// retain the byte even after its page has changed and its frame has aged out.
fn verify_paging(dir: &Path) {
    let rom = program(&[0xf0, 0, 0xea, 0, 0xc0, 0x18, 0xf9]);
    let session = Session::open(rom.clone(), None, 1).unwrap();
    let c = session.connect(true).unwrap();
    let i = c.status().unwrap().identity;
    let mut held = vec![];
    let mut frames = vec![];
    for n in 0..=PAGE_LIMIT {
        let mask = (n % 16) as u8;
        c.set_buttons(Request::new(&i, format!("input-{n}")), mask)
            .unwrap();
        let cap = take(&c, &i, n);
        assert_eq!(cap.snapshot.read(0xc000, 1).unwrap(), [0xcf & !mask]);
        frames.push(digest(&cap.snapshot.read(0xc000, 4096).unwrap()));
        if n == 0 || n == PAGE_LIMIT {
            held.push(cap);
        }
    }
    let status = c.status().unwrap();
    let first = status.earliest.unwrap();
    assert!(first > 1);
    for n in [first, status.frame] {
        let cap = c.capture(&i.run_id, Some(n)).unwrap();
        assert_eq!(
            digest(&cap.snapshot.read(0xc000, 4096).unwrap()),
            frames[n as usize - 1]
        );
    }
    let dir = dir.join("paging");
    let log = export(&c, &dir, &held).unwrap();
    assert_eq!(log.inputs.len(), PAGE_LIMIT + 1);
    for (n, input) in log.inputs.iter().enumerate() {
        assert_eq!(
            (input.boundary, input.cycle),
            (n as u64, n as u64 * FRAME_CYCLES)
        );
    }
    let replay = Replay::load(&dir).unwrap();
    replay
        .play(rom, None, 0, false, &dir, |cap| {
            assert_eq!(
                digest(&cap.snapshot.read(0xc000, 4096).unwrap()),
                frames[cap.snapshot.frame as usize - 1]
            );
        })
        .unwrap();
    let mut bad = serde_json::json!(replay);
    bad["unexpected"] = true.into();
    let invalid = dir.join("invalid");
    fs::create_dir(&invalid).unwrap();
    fs::write(
        invalid.join("replay.json"),
        serde_json::to_vec(&bad).unwrap(),
    )
    .unwrap();
    assert!(matches!(
        Replay::load(&invalid),
        Err(ReplayError::Invalid(_))
    ));
}

fn verify_handoff(root: &Path) {
    let (session, first, i) = setup(10);
    first.set_buttons(Request::new(&i, "right"), 1).unwrap();
    let a = take(&first, &i, 1);
    first.revoke().unwrap();
    let second = session.connect(true).unwrap();
    let release = second.inputs(&i.run_id, 1, 1).unwrap();
    assert_eq!(
        release.inputs,
        [Input {
            boundary: 1,
            cycle: FRAME_CYCLES,
            buttons: 0
        }]
    );
    let b = take(&second, &i, 2);
    assert_eq!(b.snapshot.cpu.buttons, 0);
    let dir = root.join("handoff");
    let log = export(&second, &dir, &[a, b]).unwrap();
    log.play(program(&[0x18, 0xfe]), None, 0, false, &dir, |_| {})
        .unwrap();
}

fn verify_color(root: &Path) {
    let mut rom = program(&[0x3e, 1, 0xe0, 0x4d, 0x10, 0, 0x18, 0xfe]);
    rom[0x143] = 0xc0;
    rom[0x14d] = 0x27;
    let session = Session::open(rom.clone(), None, 0).unwrap();
    let c = session.connect(true).unwrap();
    let i = c.status().unwrap().identity;
    assert_eq!(i.profile.system, "CGB");
    assert_eq!(i.profile.startup_profile, "cgb-entry-v1");
    let a = take(&c, &i, 1);
    assert_eq!(a.snapshot.read(0xff4d, 1).unwrap(), [0xfe]);
    assert_eq!(a.snapshot.cycle, FRAME_CYCLES);
    assert!(matches!(
        c.step_with(
            Request::new(&i, "short"),
            2,
            Arc::new(AtomicBool::new(false))
        ),
        Err(Error::Interrupted { elapsed: 2, .. })
    ));
    c.set_buttons(Request::new(&i, "right"), 1).unwrap();
    let b = take(&c, &i, 2);
    let dir = root.join("color");
    let log = export(&c, &dir, &[a, b]).unwrap();
    assert_eq!(log.inputs.last().unwrap().cycle, FRAME_CYCLES + 2);
    log.play(rom, None, 0, false, &dir, |_| {}).unwrap();
}

#[test]
fn sound_is_bounded_drainable_and_flushed_on_pause_reset_and_handoff() {
    // Trigger a 512 Hz pulse and loop without any further APU writes.
    let session = Session::open(
        program(&[
            0x3e, 0xf0, 0xe0, 0x12, 0xaf, 0xe0, 0x13, 0x3e, 0x87, 0xe0, 0x14, 0x18, 0xfe,
        ]),
        None,
        0,
    )
    .unwrap();
    let c = session.connect(true).unwrap();
    let i = c.status().unwrap().identity;
    let req = |name| Request::new(&i, name);
    assert_eq!(session.drain_audio(1), Err(Error::InvalidRange));
    assert!(session.drain_audio(2).unwrap().is_empty());
    let first = take(&c, &i, 0);
    assert_eq!(first.snapshot.read(0xff12, 1).unwrap(), [0xf0]);
    let pcm = session.drain_audio(usize::MAX).unwrap();
    assert_eq!(
        pcm.len() as u64,
        (FRAME_CYCLES * u64::from(AUDIO_HZ) / CLOCK) * 2
    );
    assert!(pcm.iter().any(|&s| s > 0) && pcm.iter().any(|&s| s < 0));
    assert_eq!(c.status().unwrap().cycle, first.snapshot.cycle);
    for n in 1..8 {
        take(&c, &i, n);
    }
    assert_eq!(
        session.drain_audio(usize::MAX).unwrap().len(),
        2 * AUDIO_QUEUE_FRAMES
    );
    c.resume(req("play")).unwrap();
    c.pause(req("pause")).unwrap();
    assert!(session.drain_audio(64).unwrap().is_empty());
    take(&c, &i, 8);
    c.reset(req("reset")).unwrap();
    assert!(session.drain_audio(64).unwrap().is_empty());
    take(&c, &c.status().unwrap().identity, 9);
    c.revoke().unwrap();
    assert!(session.drain_audio(64).unwrap().is_empty());
}
