//! Compare a Pressure Plate candidate without relaxing Pocket's replay verifier.
// SPDX-License-Identifier: MIT
use rgb_pocket_session::{
    Capture, Error, Field, Game, Request, STEP_BUDGET, Session, digest, local::read_regular,
    replay::Replay,
};
use serde_json::json;
use std::{env, fs::OpenOptions, io::Write, os::unix::fs::OpenOptionsExt, path::Path, sync::Arc};

// Eight-by-eight crop of docs/journal/P05/control/on-plate.png, decoded RGB8.
const CLEAR: &str = "fbad57ed8c28f93ce7737b6fcf2be4f56b3c3c38cf81609ad45dfb989cc4d1ad";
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
}
impl Door {
    fn see(&mut self, cap: &Capture) {
        let s = &cap.snapshot;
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
    let read = |base: &Path, name: &str| {
        read_regular(&base.join(name), 65536).map_err(|_| "missing build file")
    };
    let replay = Replay::load(recording).map_err(|_| "recording unavailable")?;
    let last = replay.checkpoints.last().ok_or("no checkpoints")?.frame;
    if last > 3600 || replay.profile.initial_save_sha256.is_some() {
        return Err("requires a short cold-boot recording without an initial save".into());
    }
    let mut before = Door::default();
    replay
        .play(
            read(original, "game.gb")?,
            Some(read(original, "game.inspect.json")?),
            1,
            false,
            recording,
            |cap| before.see(cap),
        )
        .map_err(|_| "original replay or starting conditions did not verify")?;
    if before.first == 0 || !before.crossed {
        return Err("record through the first latch change and crossing".into());
    }
    let session = Session::open(
        read(candidate, "game.gb")?,
        Some(read(candidate, "game.inspect.json")?),
        1,
    )
    .map_err(|_| "invalid candidate")?;
    let c = session.connect(true).map_err(|_| "candidate unavailable")?;
    let mut status = c.status().map_err(|_| "candidate unavailable")?;
    let p = &status.identity.profile;
    if p.engine_revision != replay.profile.engine_revision
        || p.system != replay.profile.system
        || p.startup_profile != replay.profile.startup_profile
        || p.initial_save_sha256.is_some()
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
    println!(
        "{}",
        json!({"pass":passed,"original":replay.profile.rom_sha256,"candidate":status.identity.profile.rom_sha256,
        "before":before.first,"after":after.first,"crossed":after.crossed,"clear":after.open_pixels,
        "schedule":digest(&serde_json::to_vec(&replay.inputs).unwrap()),"engine":replay.profile.engine_revision})
    );
    Ok(())
}
fn main() -> Result<(), String> {
    run()
}
