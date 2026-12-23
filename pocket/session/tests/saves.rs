//! Synthetic battery cartridge. All file tests use private temporary directories.
use rgb_pocket_session::{Game, Request, SAVE_RAM_BYTES, Session, digest, replay, save};
use std::{
    fs::{self, DirBuilder, OpenOptions},
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, symlink},
    path::{Path, PathBuf},
    process::Command,
};

struct Temp(PathBuf);

impl Temp {
    fn new() -> Self {
        let mut nonce = [0; 16];
        getrandom::fill(&mut nonce).unwrap();
        let dir = std::env::temp_dir().canonicalize().unwrap().join(format!(
            "pocket-battery-{:032x}",
            u128::from_le_bytes(nonce)
        ));
        DirBuilder::new().mode(0o700).create(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn write_private(path: &Path, bytes: &[u8]) {
    OpenOptions::new()
        .mode(0o600)
        .create_new(true)
        .write(true)
        .open(path)
        .unwrap()
        .write_all(bytes)
        .unwrap();
}

fn synthetic(complete: bool) -> Vec<u8> {
    let mut rom = vec![0; 512 * 1024];
    rom[0x143] = 0xc0;
    rom[0x147..=0x149].copy_from_slice(&[0x1b, 4, 2]);
    rom[0x100..0x103].copy_from_slice(&[0xc3, 0x50, 0x01]);
    let mut code = vec![
        0x3e, 0x0a, 0xea, 0, 0, // Enable physical RAM.
        0xfa, 0, 0xa0, 0xea, 0, 0xc0, // Preserve the observed initial byte.
        0x3c, 0xea, 0, 0xa0, // Increment battery byte.
    ];
    if complete {
        code.extend([0xaf, 0xea, 0, 0]); // Commit by disabling RAM.
    }
    code.extend([0x18, 0xfe]);
    rom[0x150..0x150 + code.len()].copy_from_slice(&code);
    rom[0x14d] = rom[0x134..=0x14c]
        .iter()
        .fold(0u8, |sum, &byte| sum.wrapping_sub(byte).wrapping_sub(1));
    let global = rom
        .iter()
        .fold(0u16, |sum, &byte| sum.wrapping_add(u16::from(byte)));
    rom[0x14e..0x150].copy_from_slice(&global.to_be_bytes());
    rom
}

#[test]
fn replay_verifies_exact_initial_copy_before_executing_and_leaves_both_files() {
    let temp = Temp::new();
    let rom = synthetic(true);
    let rom_id = digest(&rom);
    let a = [0x20; SAVE_RAM_BYTES];
    let b = [0x50; SAVE_RAM_BYTES];
    let file_a = temp.0.join("prior-a.sav");
    let file_b = temp.0.join("prior-b.sav");
    let encoded_a = save::encode(&rom_id, &a).unwrap();
    let encoded_b = save::encode(&rom_id, &b).unwrap();
    write_private(&file_a, &encoded_a);
    write_private(&file_b, &encoded_b);
    let start_a = save::read_copy(&file_a, &rom_id).unwrap();
    let start_b = save::read_copy(&file_b, &rom_id).unwrap();
    let session = Session::open_with_save(rom.clone(), None, 2, Some(&start_a)).unwrap();
    let client = session.connect(true).unwrap();
    let id = client.status().unwrap().identity;
    let cap = client.step(Request::new(&id, "step")).unwrap();
    assert!(matches!(cap.snapshot.game, Game::Unavailable { .. }));
    assert_eq!(cap.snapshot.cpu.ram_bank, None);
    assert_eq!(
        cap.snapshot.cpu.unavailable[0].reason,
        "cartridge_ram_disabled"
    );
    assert_eq!(cap.snapshot.read(0xc000, 1).unwrap(), [0x20]);
    assert!(cap.snapshot.read(0xa000, 1).is_err());
    let (generation, image) = session.committed_save().unwrap().unwrap();
    assert_eq!(generation, 1);
    assert_eq!(image[0], 0x21);
    // Neither the direct verifier nor a hash of the same profile belongs
    // in any attached MCP reply. Private local export remains verifiable.
    use rgb_pocket_session::tools::{Call, Endpoint};
    use serde_json::json;
    let initial = client
        .inputs(&id.run_id, 0, 1)
        .unwrap()
        .initial_state_sha256;
    let mut observer =
        Endpoint::attached(session.id.clone(), session.connect(false).unwrap(), false);
    for (name, args) in [
        ("sessions", json!({})),
        (
            "replay_log",
            json!({"session": session.id, "run": id.run_id}),
        ),
        ("capture", json!({"session": session.id, "run": id.run_id})),
        (
            "history",
            json!({"session": session.id, "run": id.run_id, "first":1, "last":1}),
        ),
        ("capture", json!({"session": session.id, "run": "stale"})),
    ] {
        let outcome = observer.call(Call {
            name: name.into(),
            arguments: args.as_object().unwrap().clone(),
        });
        assert_eq!(
            outcome.error,
            args["run"] == "stale",
            "{name}: {}",
            outcome.data
        );
        let json = outcome.data.to_string();
        assert!(
            !json.contains(&digest(&a)) && !json.contains(&initial),
            "{name}"
        );
    }
    let dir = temp.0.join("recording");
    let replay = replay::export(&client, &dir, &[cap]).unwrap();
    assert_eq!(replay.profile.initial_save_sha256, Some(digest(&a)));
    assert!(!dir.join("frame-1.bin").exists());
    assert!(
        replay
            .play(rom.clone(), None, 0, false, &dir, |_| panic!(
                "missing save executed"
            ))
            .is_err()
    );
    assert!(
        replay
            .play_with_save(rom.clone(), None, 0, &dir, &start_b, |_| panic!(
                "wrong save executed"
            ))
            .is_err()
    );
    assert_eq!(
        replay
            .play_with_save(rom.clone(), None, 0, &dir, &start_a, |_| {})
            .unwrap()
            .frame,
        1
    );
    let rom_path = temp.0.join("fixture.gbc");
    write_private(&rom_path, &rom);
    let run = |copy: &Path| {
        Command::new(env!("CARGO_BIN_EXE_rgb-pocket-replay"))
            .arg(&dir)
            .arg(&rom_path)
            .arg("--initial-save")
            .arg(copy)
            .output()
            .unwrap()
    };
    assert!(run(&file_a).status.success());
    assert!(!run(&file_b).status.success());
    assert_eq!(fs::read(&file_a).unwrap(), encoded_a);
    assert_eq!(fs::read(&file_b).unwrap(), encoded_b);
    assert!(save::read_copy(&file_a, &digest(&synthetic(false))).is_err());

    let reset = client.reset(Request::new(&id, "reset")).unwrap();
    assert_eq!(
        reset.identity.profile.initial_save_sha256,
        Some(digest(image.as_slice()))
    );
    let cap = client.step(Request::new(&reset.identity, "next")).unwrap();
    assert_eq!(cap.snapshot.read(0xc000, 1).unwrap(), [0x21]);
}

#[test]
fn enabled_bank_is_visible_to_trusted_snapshots_and_partial_writes_are_uncommitted() {
    let session = Session::open(synthetic(false), None, 0).unwrap();
    let client = session.connect(true).unwrap();
    let id = client.status().unwrap().identity;
    let cap = client.step(Request::new(&id, "step")).unwrap();
    assert_eq!(cap.snapshot.cpu.ram_bank, Some(0));
    assert_eq!(cap.snapshot.read(0xa000, 2).unwrap(), [0, 0xff]);
    use rgb_pocket_session::tools::{Call, Endpoint};
    use serde_json::json;
    let mut observer = Endpoint::attached(session.id.clone(), client, false);
    let capture = observer.call(Call {
        name: "capture".into(),
        arguments: json!({"session": session.id, "run": id.run_id})
            .as_object()
            .unwrap()
            .clone(),
    });
    assert!(!capture.error);
    assert_eq!(capture.data["machine"]["ram_bank"], 0);
    assert!(capture.data["machine"].get("memory_sha256").is_none());
    assert!(capture.data.get("initial_save_sha256").is_none());
    for (address, length, allowed) in [(0x9fff, 1, true), (0x9fff, 2, false), (0xa000, 1, false)] {
        let result = observer.call(Call {
            name: "read_memory".into(),
            arguments: json!({"capture_id": cap.id, "address": address, "length": length})
                .as_object()
                .unwrap()
                .clone(),
        });
        assert_eq!(!result.error, allowed);
        if !allowed {
            assert_eq!(result.data["reason"], "forbidden");
        }
    }
    let (generation, bytes) = session.committed_save().unwrap().unwrap();
    assert_eq!(generation, 0);
    assert_eq!(bytes[0], 0xff);
}

#[test]
fn store_reopens_committed_transaction_and_preserves_damaged_or_newer_data() {
    let temp = Temp::new();
    let rom = synthetic(true);
    let rom_id = digest(&rom);
    let mut store = save::Store::open(&temp.0, &rom_id).unwrap();
    assert!(store.initial().is_none());
    assert_eq!(
        save::Store::open(&temp.0, &rom_id).err().unwrap().kind(),
        std::io::ErrorKind::WouldBlock
    );
    let first = [0x23; SAVE_RAM_BYTES];
    let next = [0x29; SAVE_RAM_BYTES];
    store.flush(&first).unwrap();
    drop(store);
    let mut store = save::Store::open(&temp.0, &rom_id).unwrap();
    assert_eq!(store.initial(), Some(&first));
    let dir = temp.0.join("RGB Pocket Saves").join(&rom_id);
    let file = dir.join("battery.sav");
    let unrelated = temp.0.join("other");
    write_private(&unrelated, b"unrelated");
    fs::rename(&file, dir.join("original")).unwrap();
    symlink(&unrelated, &file).unwrap();
    assert!(store.flush(&next).is_err());
    assert_eq!(fs::read(&unrelated).unwrap(), b"unrelated");
    assert!(file.symlink_metadata().unwrap().is_symlink());
    fs::remove_file(&file).unwrap();
    write_private(&file, b"damaged");
    assert!(store.flush(&next).is_err());
    assert_eq!(fs::read(&file).unwrap(), b"damaged");
    fs::remove_file(&file).unwrap();
    let newer = save::encode(&rom_id, &[0x27; SAVE_RAM_BYTES]).unwrap();
    write_private(&file, &newer);
    assert!(store.flush(&next).is_err());
    assert_eq!(fs::read(&file).unwrap(), newer);
    fs::rename(dir.join("original"), &file).unwrap();
    store.flush(&next).unwrap();
    drop(store);
    assert_eq!(
        save::Store::open(&temp.0, &rom_id).unwrap().initial(),
        Some(&next)
    );
    assert!(
        save::Store::open(&temp.0, &digest(&synthetic(false)))
            .unwrap()
            .initial()
            .is_none()
    );
}
