//! Compare a Pressure Plate candidate without relaxing Pocket's replay verifier.
// SPDX-License-Identifier: MIT
use rgb_pocket_session::{
    Capture, Error, Field, Game, Request, STEP_BUDGET, Session, digest, local::read_regular,
    replay::Replay, save,
};
use serde_json::{Value, json};
use std::{env, fs::OpenOptions, io::Write, os::unix::fs::OpenOptionsExt, path::Path, sync::Arc};

// Eight-by-eight crop of docs/journal/P05/control/on-plate.png, decoded RGB8.
const CLEAR: &str = "fbad57ed8c28f93ce7737b6fcf2be4f56b3c3c38cf81609ad45dfb989cc4d1ad";
// These observations come from the same completed scans that drive comparison.
// Missing OAM or LCD state invalidates the sprite sample, never silently lowers a peak.
#[derive(Default)]
struct Sample {
    count: u64,
    last: u64,
    min_sp: Option<u16>,
    max_line: u8,
    sprites: usize,
    unavailable: bool,
}
impl Sample {
    fn see(&mut self, cap: &Capture) {
        let s = &cap.snapshot;
        self.count += 1;
        self.last = s.frame;
        self.min_sp = Some(self.min_sp.map_or(s.cpu.sp, |n| n.min(s.cpu.sp)));
        self.observe_sprites(
            s.read(0xff40, 1).ok().map(|b| b[0]),
            s.read(0xfe00, 160).ok().as_deref(),
        );
    }
    fn observe_sprites(&mut self, control: Option<u8>, oam: Option<&[u8]>) {
        let (Some(control), Some(oam)) = (control, oam.filter(|v| v.len() == 160)) else {
            self.unavailable = true;
            return;
        };
        if control & 2 == 0 {
            return;
        }
        let height = if control & 4 == 0 { 8 } else { 16 };
        let mut lines = [0u8; 144];
        let mut used = 0;
        for slot in oam.as_chunks::<4>().0 {
            let y = i16::from(slot[0]) - 16;
            if y + height <= 0 || y >= 144 {
                continue;
            }
            used += 1;
            for n in &mut lines[y.max(0) as usize..(y + height).min(144) as usize] {
                *n += 1;
                self.max_line = self.max_line.max(*n);
            }
        }
        self.sprites = self.sprites.max(used);
    }
    fn compare(&self, next: &Self) -> Value {
        if self.count == 0
            || self.count != next.count
            || self.count != self.last
            || self.last != next.last
        {
            return Value::Null;
        }
        let measured = !self.unavailable && !next.unavailable;
        json!({"mode":"inspection", "first":1, "last":self.last,
            "min_sp":[self.min_sp,next.min_sp],
            "peak_line":measured.then_some([self.max_line,next.max_line]),
            "sprites":measured.then_some([self.sprites,next.sprites])})
    }
}

#[derive(Default)]
struct Door {
    closed: bool,
    first: u64,
    x: u8,
    y: u8,
    crossed: bool,
    open_pixels: bool,
    outside: String,
    picture: Vec<u8>,
    sample: Sample,
}
impl Door {
    fn see(&mut self, cap: &Capture) {
        let s = &cap.snapshot;
        self.sample.see(cap);
        let Game::Available { objects, .. } = &s.game else {
            return;
        };
        let Some(Field::Bool(open)) = objects.get("door").and_then(|o| o.get("open")) else {
            return;
        };
        let Some(player) = objects.get("player") else {
            return;
        };
        let (Some(Field::U8(x)), Some(Field::U8(y))) = (player.get("x"), player.get("y")) else {
            return;
        };
        if !open {
            self.closed = true;
            return;
        }
        if self.closed && self.first == 0 {
            self.first = s.frame;
            self.x = *x;
            self.y = *y;
            let mut inside = Vec::new();
            let mut outside = Vec::new();
            for (i, p) in s.pixels.as_chunks::<3>().0.iter().enumerate() {
                if (72..80).contains(&(i % 160)) && (64..72).contains(&(i / 160)) {
                    inside.extend_from_slice(p);
                } else {
                    outside.extend_from_slice(p);
                }
            }
            self.open_pixels = digest(&inside) == CLEAR;
            self.outside = digest(&outside);
            self.picture = s.png().unwrap_or_default();
        }
        if self.first > 0 && *x > 9 && *y == 8 {
            self.crossed = true;
        }
    }
}
fn run() -> Result<(), String> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args.len() != 3 {
        return Err("expected original build, recording and private candidate folder".into());
    }
    let original = Path::new(&args[0]);
    let recording = Path::new(&args[1]);
    let candidate = Path::new(&args[2]);
    let result = compare(original, recording, candidate)?;
    println!("{result}");
    Ok(())
}

fn compare(original: &Path, recording: &Path, candidate: &Path) -> Result<Value, String> {
    let read = |base: &Path, name: &str| {
        read_regular(&base.join(name), 65536).map_err(|_| "missing build file")
    };
    let replay = Replay::load(recording).map_err(|_| "recording unavailable")?;
    let last = replay.checkpoints.last().ok_or("no checkpoints")?.frame;
    if last > 3600 {
        return Err("choose a recording of at most 3600 frames".into());
    }
    // Read one authenticated private copy after the build guest has gone away.
    // Both independent workers get those exact bytes, never a writer or live save.
    let initial = replay
        .profile
        .initial_save_sha256
        .as_ref()
        .map(|expected| {
            let bytes = save::read_copy(&recording.join("initial.sav"), &replay.profile.rom_sha256)
                .map_err(
                    |_| "supply the original private initial.sav copy in the recording folder",
                )?;
            if digest(&bytes) != *expected {
                return Err("initial save does not match this recording");
            }
            Ok(bytes)
        })
        .transpose()?;
    let initial = initial.as_ref().map(|bytes| bytes.as_slice());
    let original_session = Session::open_with_save(
        read(original, "game.gb")?,
        Some(read(original, "game.inspect.json")?),
        1,
        initial,
    )
    .map_err(|_| "original cartridge or initial save incompatible")?;
    let verified = replay
        .controller(&original_session)
        .map_err(|_| "original starting conditions did not verify")?;
    let mut before = Door::default();
    replay
        .drive(verified, false, recording, Arc::default(), |cap| {
            before.see(cap)
        })
        .map_err(|_| "original replay did not verify")?;
    if before.first == 0 || !before.crossed {
        return Err("record through the first latch change and crossing".into());
    }
    let session = Session::open_with_save(
        read(candidate, "game.gb")?,
        Some(read(candidate, "game.inspect.json")?),
        1,
        initial,
    )
    .map_err(|_| "candidate cartridge or initial save incompatible")?;
    let c = session.connect(true).map_err(|_| "candidate unavailable")?;
    let mut status = c.status().map_err(|_| "candidate unavailable")?;
    let p = &status.identity.profile;
    if p.engine_revision != replay.profile.engine_revision
        || p.system != replay.profile.system
        || p.startup_profile != replay.profile.startup_profile
        || p.initial_save_sha256 != replay.profile.initial_save_sha256
    {
        return Err("different starting conditions".into());
    }
    let mut after = Door::default();
    let mut changes = replay.inputs.iter().peekable();
    let end = replay.checkpoints.last().unwrap().cycle;
    while status.cycle < end {
        let request = |tag: &str| Request::new(&status.identity, format!("{tag}-{}", status.cycle));
        if changes.peek().is_some_and(|i| i.cycle == status.cycle) {
            let input = changes.next().unwrap();
            c.set_buttons(request("input"), input.buttons)
                .map_err(|_| "input failed")?;
        }
        let next = changes.peek().map_or(end, |i| i.cycle);
        let budget = next
            .checked_sub(status.cycle)
            .ok_or("missed input cycle")?
            .min(STEP_BUDGET);
        match c.step_with(request("step"), budget, Arc::default()) {
            Ok(cap) => {
                after.see(&cap);
                c.release(&cap.id).map_err(|_| "release failed")?;
            }
            Err(Error::Interrupted { status: stop, .. })
                if stop.cycle == next && stop.fault.is_none() => {}
            _ => return Err("candidate could not reproduce cycle schedule".into()),
        }
        let previous = status.cycle;
        status = c.status().map_err(|_| "candidate stopped")?;
        if status.cycle <= previous || status.cycle > next {
            return Err("candidate missed an input".into());
        }
    }
    if changes.next().is_some() {
        return Err("incomplete log".into());
    }
    for (file, picture) in [
        ("before.png", &before.picture),
        ("after.png", &after.picture),
    ] {
        if !picture.is_empty() {
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(candidate.join(file))
                .and_then(|mut f| f.write_all(picture))
                .map_err(|_| "cannot retain comparison")?;
        }
    }
    let passed = after.open_pixels
        && after.crossed
        && (after.x, after.y) == (7, 9)
        && (before.x, before.y) == (after.x, after.y)
        && before.outside == after.outside;
    Ok(
        json!({"pass":passed,"original":replay.profile.rom_sha256,"candidate":status.identity.profile.rom_sha256,
        "before":before.first,"after":after.first,"crossed":after.crossed,"clear":after.open_pixels,
        "schedule":digest(&serde_json::to_vec(&replay.inputs).unwrap()),"engine":replay.profile.engine_revision,
        "samples":before.sample.compare(&after.sample)}),
    )
}
fn main() -> Result<(), String> {
    run()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rgb_pocket_session::{SAVE_RAM_BYTES, replay};
    use std::{fs, os::unix::fs::DirBuilderExt};

    #[test]
    fn sprite_pressure_counts_partially_visible_slots_and_ignores_disabled_objects() {
        let mut oam = [0; 160];
        for slot in 0..11 {
            oam[slot * 4] = 56;
        } // Eleven share line 40, regardless of X.
        oam[44] = 159; // bottom pixel row only
        oam[48] = 160; // below display
        oam[52] = 8; // clips entirely at 8px but partly visible at 16px
        oam[56] = 48; // only a tall sprite reaches line 40
        let mut sample = Sample::default();
        sample.observe_sprites(Some(0x80), Some(&oam));
        assert_eq!((sample.max_line, sample.sprites), (0, 0));
        sample.observe_sprites(Some(0x82), Some(&oam));
        assert_eq!((sample.max_line, sample.sprites), (11, 13));
        sample.observe_sprites(Some(0x86), Some(&oam));
        assert_eq!((sample.max_line, sample.sprites), (12, 14));
        sample.observe_sprites(Some(0x82), None);
        assert!(sample.unavailable);
    }

    #[test]
    fn unmatched_samples_are_unknown() {
        let mut a = Sample {
            count: 2,
            last: 2,
            ..Default::default()
        };
        let b = Sample {
            count: 3,
            last: 3,
            ..Default::default()
        };
        assert!(a.compare(&b).is_null());
        a.last = 3;
        assert!(a.compare(&b).is_null());
        a.count = 3;
        a.unavailable = true;
        assert!(a.compare(&b)["sprites"].is_null());
    }

    #[test]
    #[ignore = "uses the two pinned synthetic cartridges from RGB_STUDIO_DOORS"]
    fn nonempty_initial_save() {
        let fixtures = std::path::PathBuf::from(env::var_os("RGB_STUDIO_DOORS").unwrap());
        let dir = env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("rgb-save-{}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        let _cleanup = Cleanup(&dir);
        struct Cleanup<'a>(&'a Path);
        impl Drop for Cleanup<'_> {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(self.0);
            }
        }
        // Add an 8 KiB battery to copies of the two original development ROMs.
        // A tiny startup check reads the save marker before entering the game.
        // An erased or misinterpreted image cannot reach the plate or crossing.
        let fixture = |prefix: &str, marker: u8| {
            let src = fs::read_dir(fixtures.join("Builds"))
                .unwrap()
                .flatten()
                .find(|e| e.file_name().to_string_lossy().starts_with(prefix))
                .unwrap()
                .path();
            let mut rom = fs::read(src.join("game.gb")).unwrap();
            assert_eq!(digest(&rom), src.file_name().unwrap().to_str().unwrap());
            assert_eq!(&rom[0x100..0x104], &[0, 0xc3, 0x51, 1]);
            let start = [
                0x3e, 0x0a, 0xea, 0, 0, // enable battery RAM
                0xfa, 0, 0xa0, 0xfe, marker, // read and compare the first byte
                0x20, 0xfe, // wait on incompatible game progress
                0xaf, 0xea, 0, 0, // disable RAM without writing it
                0xc3, 0x51, 1, // continue to the game entry point
            ];
            let slot = &mut rom[0x3f80..0x3f80 + start.len()];
            assert!(slot.iter().all(|v| *v == 0xff));
            slot.copy_from_slice(&start);
            rom[0x102..0x104].copy_from_slice(&[0x80, 0x3f]);
            rom[0x147] = 0x1b;
            rom[0x149] = 2;
            rom[0x14d] = rom[0x134..=0x14c]
                .iter()
                .fold(0u8, |a, b| a.wrapping_sub(*b).wrapping_sub(1));
            rom[0x14e..0x150].fill(0);
            let sum = rom.iter().fold(0u16, |a, b| a.wrapping_add(u16::from(*b)));
            rom[0x14e..0x150].copy_from_slice(&sum.to_be_bytes());
            let mut layout: Value =
                serde_json::from_slice(&fs::read(src.join("game.inspect.json")).unwrap()).unwrap();
            layout["rom_sha256"] = json!(digest(&rom));
            let layout = serde_json::to_vec(&layout).unwrap();
            let folder = dir.join(format!("{prefix}-{marker}"));
            fs::create_dir(&folder).unwrap();
            fs::write(folder.join("game.gb"), &rom).unwrap();
            fs::write(folder.join("game.inspect.json"), &layout).unwrap();
            (folder, rom, layout)
        };
        let (original, rom, layout) = fixture("aacf2bf63c", 0x56);
        let (candidate, _, _) = fixture("4698834cea", 0x56);
        let (incompatible, _, _) = fixture("4698834cea", 0x55);
        let recording = dir.join("replay");
        let hash = digest(&rom);
        let bytes = [0x56; SAVE_RAM_BYTES];
        let session = Session::open_with_save(rom, Some(layout), 1, Some(&bytes)).unwrap();
        let c = session.connect(true).unwrap();
        let id = c.status().unwrap().identity;
        let mut last = None;
        for frame in 1..=56 {
            let buttons = match frame {
                6..=10 | 30..=34 | 38..=42 | 46..=50 => 1,
                14..=18 => 8,
                22..=26 => 4,
                _ => 0,
            };
            c.set_buttons(Request::new(&id, format!("input-{frame}")), buttons)
                .unwrap();
            let cap = c.step(Request::new(&id, format!("step-{frame}"))).unwrap();
            c.release(&cap.id).unwrap();
            last = Some(cap);
        }
        replay::export_digest(&c, &recording, &[last.unwrap()]).unwrap();
        let initial = recording.join("initial.sav");
        let check = || compare(&original, &recording, &candidate);
        assert!(check().unwrap_err().contains("initial.sav"));
        let encoded = save::encode(&hash, &bytes).unwrap();
        let wrong = save::encode(&hash, &[0x55; SAVE_RAM_BYTES]).unwrap();
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&initial)
            .unwrap();
        file.write_all(&wrong).unwrap();
        drop(file);
        assert!(check().unwrap_err().contains("does not match"));
        fs::write(&initial, &encoded).unwrap();
        let report = check().unwrap();
        assert_eq!(report["pass"], true);
        assert_eq!(report["samples"]["last"], 56);
        assert!(!report.to_string().contains(&digest(&bytes)));
        let mismatch = compare(&original, &recording, &incompatible);
        match mismatch {
            Ok(value) => assert_eq!(value["pass"], false),
            Err(reason) => assert!(reason.contains("candidate"), "{reason}"),
        }
        assert_eq!(fs::read(initial).unwrap(), encoded);
    }
}
