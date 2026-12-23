//! Local evidence bundles. File names are derived from frame numbers, never from paths in JSON.
use crate::*;
use rgb_emulator::StopReason;
use serde_json::{Value, json};
use std::{
    fs, io,
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint {
    pub frame: u64,
    pub cycle: u64,
    pub observation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Replay {
    #[serde(flatten)]
    pub profile: Profile,
    pub initial_state_sha256: String,
    pub inputs: Vec<Input>,
    pub checkpoints: Vec<Checkpoint>,
}

#[derive(Debug)]
pub enum ReplayError {
    Io(io::Error),
    Session(Error),
    Invalid(&'static str),
    Diverged {
        frame: u64,
        expected: Box<Value>,
        actual: Box<Value>,
    },
}

impl ReplayError {
    /// Save the first differing checkpoint to a new private file chosen by
    /// the caller. Never derive an output path from the imported recording.
    pub fn save_difference(&self, path: &Path) -> io::Result<()> {
        let Self::Diverged {
            frame,
            expected,
            actual,
        } = self
        else {
            return Err(io::ErrorKind::InvalidInput.into());
        };
        #[derive(Serialize)]
        struct Difference<'a> {
            frame: u64,
            expected: &'a Value,
            actual: &'a Value,
        }
        let bytes = serde_json::to_vec_pretty(&Difference {
            frame: *frame,
            expected,
            actual,
        })?;
        write_new(path, &bytes)
    }
}
impl From<io::Error> for ReplayError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}
impl From<Error> for ReplayError {
    fn from(e: Error) -> Self {
        Self::Session(e)
    }
}
type Checked<T> = std::result::Result<T, ReplayError>;

fn read(path: &Path, limit: usize) -> Checked<Vec<u8>> {
    Ok(local::read_regular(path, limit)?)
}

fn picture_digest(path: &Path) -> Checked<String> {
    let bytes = read(path, 1024 * 1024)?;
    let mut reader = png::Decoder::new(io::Cursor::new(bytes))
        .read_info()
        .map_err(|_| ReplayError::Invalid("invalid checkpoint PNG"))?;
    let info = reader.info();
    if (info.width, info.height, info.color_type, info.bit_depth)
        != (160, 144, png::ColorType::Rgb, png::BitDepth::Eight)
    {
        return Err(ReplayError::Invalid(
            "invalid checkpoint dimensions or format",
        ));
    }
    let mut rgb = vec![0; 160 * 144 * 3];
    reader
        .next_frame(&mut rgb)
        .map_err(|_| ReplayError::Invalid("incomplete checkpoint PNG"))?;
    Ok(digest(&rgb))
}

impl Capture {
    pub fn observation(&self) -> Value {
        let s = &self.snapshot;
        let mut record = json!(s.identity);
        record["capture_id"] = json!(self.id);
        record["frame"] = json!(s.frame);
        record["cycle"] = json!(s.cycle);
        record["machine"] = json!(s.cpu);
        record["machine"]["mapped_memory"] = json!(format!("frame-{}.bin", s.frame));
        record["screen"] = json!({"width":160,"height":144,"format":"rgb8","rgb_sha256":s.rgb_sha256,
            "png":format!("frame-{}.png",s.frame)});
        record["game"] = json!(s.game);
        record
    }

    pub(crate) fn digest_observation(&self) -> Value {
        let mut record = self.observation();
        let machine = record["machine"].as_object_mut().unwrap();
        machine.remove("mapped_memory");
        machine.insert(
            "memory_sha256".into(),
            json!(digest(&self.snapshot.memory())),
        );
        record
    }

    fn checkpoint(&self) -> Checkpoint {
        Checkpoint {
            frame: self.snapshot.frame,
            cycle: self.snapshot.cycle,
            observation: format!("frame-{}.json", self.snapshot.frame),
        }
    }

    fn save(&self, dir: &Path, memory: MemoryEvidence) -> Checked<()> {
        let frame = self.snapshot.frame;
        let record = match memory {
            MemoryEvidence::Digest => self.digest_observation(),
            MemoryEvidence::Bytes => {
                write_new(
                    dir.join(format!("frame-{frame}.bin")),
                    &self.snapshot.memory(),
                )?;
                self.observation()
            }
        };
        write_new(
            dir.join(format!("frame-{frame}.png")),
            &self.snapshot.png().map_err(io::Error::other)?,
        )?;
        write_new(
            dir.join(self.checkpoint().observation),
            &serde_json::to_vec_pretty(&record).unwrap(),
        )?;
        Ok(())
    }
}

fn write_new(path: impl AsRef<Path>, bytes: &[u8]) -> io::Result<()> {
    let path = path.as_ref();
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(path)?;
    local::private(path)?;
    file.write_all(bytes)
}

// Keep incomplete recordings out of the destination. A sibling staging
// directory makes the final no-replace rename a single filesystem operation.
fn publish_bundle(dir: &Path, write: impl FnOnce(&Path) -> Checked<()>) -> Checked<()> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    use std::os::unix::fs::DirBuilderExt;
    let parent = dir
        .parent()
        .ok_or(io::ErrorKind::InvalidInput)
        .map_err(io::Error::from)?;
    let mut nonce = [0; 16];
    getrandom::fill(&mut nonce).map_err(|_| io::Error::other("random source unavailable"))?;
    let stage = parent.join(format!(".rgb-replay-{:032x}", u128::from_le_bytes(nonce)));
    fs::DirBuilder::new().mode(0o700).create(&stage)?;
    let result = (|| {
        local::private(&stage)?;
        write(&stage)?;
        renameat_with(CWD, &stage, CWD, dir, RenameFlags::NOREPLACE).map_err(io::Error::from)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(stage);
    }
    result
}

#[derive(Clone, Copy)]
enum MemoryEvidence {
    Bytes,
    Digest,
}

/// Write a fresh private directory from selected immutable captures and a paused run.
pub fn export(client: &Client, dir: &Path, captures: &[Capture]) -> Checked<Replay> {
    save_bundle(client, dir, captures, MemoryEvidence::Bytes)
}

/// Save selected observations without copying the cartridge's mapped bytes.
pub fn export_digest(client: &Client, dir: &Path, captures: &[Capture]) -> Checked<Replay> {
    save_bundle(client, dir, captures, MemoryEvidence::Digest)
}

fn save_bundle(
    client: &Client,
    dir: &Path,
    captures: &[Capture],
    memory: MemoryEvidence,
) -> Checked<Replay> {
    let status = client.status()?;
    if status.running || captures.is_empty() {
        return Err(ReplayError::Invalid("pause and select checkpoints"));
    }
    let mut last = 0;
    for c in captures {
        if *c.snapshot.identity != *status.identity || c.snapshot.frame <= last {
            return Err(ReplayError::Invalid("checkpoint identity or order"));
        }
        last = c.snapshot.frame;
    }
    let run = &status.identity.run_id;
    let mut page = client.inputs(run, 0, PAGE_LIMIT)?;
    let mut inputs = Vec::new();
    loop {
        let full = page.inputs.len() == PAGE_LIMIT;
        inputs.append(&mut page.inputs);
        if !full {
            break;
        }
        page = client.inputs(run, page.last_cycle.unwrap() + 1, PAGE_LIMIT)?;
    }
    // The evidence ends at the final selected observation. Later changes
    // would be impossible to apply or verify in this bundle.
    inputs.retain(|event| event.cycle < captures.last().unwrap().snapshot.cycle);
    if client.status()? != status {
        return Err(ReplayError::Invalid("run changed during export"));
    }
    let replay = Replay {
        profile: page.profile.clone(),
        initial_state_sha256: page.initial_state_sha256.clone(),
        inputs,
        checkpoints: captures.iter().map(Capture::checkpoint).collect(),
    };
    replay.validate(&page)?;
    // Battery RAM remains private even when mapped in a selected observation.
    let memory = if replay.profile.initial_save_sha256.is_some() {
        MemoryEvidence::Digest
    } else {
        memory
    };
    let manifest = serde_json::to_vec_pretty(&replay).unwrap();
    if manifest.len() > MAX_REPLAY_BYTES {
        return Err(ReplayError::Invalid("replay exceeds the import limit"));
    }
    publish_bundle(dir, |stage| {
        for capture in captures {
            capture.save(stage, memory)?;
        }
        write_new(stage.join("replay.json"), &manifest)?;
        Ok(())
    })?;
    Ok(replay)
}

fn canonical(mut value: Value, memory_sha256: String) -> Checked<Value> {
    let obj = value
        .as_object_mut()
        .ok_or(ReplayError::Invalid("observation"))?;
    for k in ["session_id", "run_id", "capture_id"] {
        obj.remove(k);
    }
    obj.insert("memory_sha256".into(), json!(memory_sha256));
    Ok(value)
}

const MAX_REPLAY_BYTES: usize = 8 * 1024 * 1024;

impl Replay {
    pub fn load(dir: &Path) -> Checked<Self> {
        serde_json::from_slice(&read(&dir.join("replay.json"), MAX_REPLAY_BYTES)?)
            .map_err(|_| ReplayError::Invalid("replay JSON"))
    }
    fn validate(&self, page: &InputPage) -> Checked<()> {
        if self.profile != page.profile || self.initial_state_sha256 != page.initial_state_sha256 {
            return Err(ReplayError::Invalid(
                "ROM, descriptor, revision, startup or initial save mismatch",
            ));
        }
        let quantum = if self.profile.system == "CGB" { 2 } else { 4 };
        if self
            .inputs
            .first()
            .is_none_or(|i| i.cycle != 0 || i.boundary != 0)
            || self.inputs.iter().any(|i| i.cycle % quantum != 0)
            || self
                .inputs
                .windows(2)
                .any(|p| p[0].cycle >= p[1].cycle || p[0].boundary > p[1].boundary)
            || self.checkpoints.is_empty()
            || self.inputs.last().unwrap().cycle >= self.checkpoints.last().unwrap().cycle
            || self.checkpoints.iter().any(|p| {
                p.frame == 0
                    || p.frame > 1_000_000
                    || p.cycle % quantum != 0
                    || p.observation != format!("frame-{}.json", p.frame)
            })
            || self
                .checkpoints
                .windows(2)
                .any(|p| p[0].frame >= p[1].frame || p[0].cycle >= p[1].cycle)
        {
            return Err(ReplayError::Invalid("invalid replay timeline"));
        }
        Ok(())
    }

    /// Drive an isolated, paused worker. A failed comparison preserves both observations.
    pub fn play(
        &self,
        rom: Vec<u8>,
        descriptor: Option<Vec<u8>>,
        seconds: u32,
        paced: bool,
        dir: &Path,
        present: impl FnMut(&Capture),
    ) -> Checked<Status> {
        let session = Session::open(rom, descriptor, seconds)?;
        let client = self.controller(&session)?;
        self.drive(client, paced, dir, Arc::default(), present)
    }

    /// Replay from a separately supplied, validated private image.
    pub fn play_with_save(
        &self,
        rom: Vec<u8>,
        descriptor: Option<Vec<u8>>,
        seconds: u32,
        dir: &Path,
        save: &[u8],
        present: impl FnMut(&Capture),
    ) -> Checked<Status> {
        let session = Session::open_with_save(rom, descriptor, seconds, Some(save))?;
        let client = self.controller(&session)?;
        self.drive(client, false, dir, Arc::default(), present)
    }

    /// Validate a fresh isolated worker before replacing a console view.
    pub fn controller(&self, session: &Session) -> Checked<Client> {
        let client = session.connect(true)?;
        self.initial_status(&client)?;
        Ok(client)
    }

    fn initial_status(&self, client: &Client) -> Checked<Status> {
        let status = client.status()?;
        self.validate(&client.inputs(&status.identity.run_id, 0, 1)?)?;
        if status.running || status.cycle != 0 || status.queued != 0 {
            return Err(ReplayError::Invalid("replay requires a fresh session"));
        }
        Ok(status)
    }

    pub fn drive(
        &self,
        client: Client,
        paced: bool,
        dir: &Path,
        cancel: Arc<AtomicBool>,
        mut present: impl FnMut(&Capture),
    ) -> Checked<Status> {
        let mut status = self.initial_status(&client)?;
        let mut changes = self.inputs.iter().peekable();
        let start = Instant::now();
        for checkpoint in &self.checkpoints {
            while status.frame < checkpoint.frame {
                let req =
                    |tag: &str| Request::new(&status.identity, format!("{tag}-{}", status.cycle));
                if let Some(change) = changes.peek() {
                    if change.cycle < status.cycle || change.boundary < status.frame {
                        return Err(ReplayError::Invalid("missed input boundary"));
                    }
                    if change.cycle == status.cycle {
                        if change.boundary != status.frame {
                            return Err(ReplayError::Invalid("wrong input boundary"));
                        }
                        client.set_buttons(req("input"), change.buttons)?;
                        changes.next();
                    }
                }
                let budget = changes
                    .peek()
                    .map_or(STEP_BUDGET, |i| (i.cycle - status.cycle).min(STEP_BUDGET));
                let cap = match client.step_with(req("step"), budget, cancel.clone()) {
                    Ok(cap) => cap,
                    Err(Error::Interrupted {
                        reason: StopReason::NoCompletedFrame,
                        status: stop,
                        ..
                    }) if changes.peek().is_some_and(|i| i.cycle == stop.cycle) => {
                        status = *stop;
                        continue;
                    }
                    Err(e) => return Err(e.into()),
                };
                status = client.status()?;
                if paced {
                    let due = Duration::from_secs_f64(status.cycle as f64 / CLOCK as f64);
                    while let Some(wait) = due.checked_sub(start.elapsed()) {
                        if cancel.load(Ordering::Acquire) {
                            return Err(ReplayError::Invalid("cancelled"));
                        }
                        std::thread::sleep(wait.min(Duration::from_millis(10)));
                    }
                }
                present(&cap);
                if status.frame == checkpoint.frame {
                    let frame = status.frame;
                    let expected: Value = serde_json::from_slice(&read(
                        &dir.join(&checkpoint.observation),
                        1024 * 1024,
                    )?)
                    .map_err(|_| ReplayError::Invalid("observation JSON"))?;
                    // Local bundles include private mapped bytes. A scripted
                    // CI recording carries only their digest, checked against
                    // the same machine mapping during replay.
                    let mut expected = expected;
                    if let Some(hash) = expected["machine"]
                        .as_object_mut()
                        .and_then(|m| m.remove("memory_sha256"))
                    {
                        if expected["machine"].get("mapped_memory").is_some()
                            || !hash.as_str().is_some_and(|s| {
                                s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
                            })
                        {
                            return Err(ReplayError::Invalid(
                                "ambiguous or invalid memory evidence",
                            ));
                        }
                        expected["machine"]["mapped_memory"] = json!(format!("frame-{frame}.bin"));
                        expected = canonical(expected, hash.as_str().unwrap().into())?;
                    } else {
                        if self.profile.initial_save_sha256.is_some() {
                            return Err(ReplayError::Invalid(
                                "battery recording contains raw memory",
                            ));
                        }
                        let mem = read(&dir.join(format!("frame-{frame}.bin")), 65536)?;
                        expected = canonical(expected, digest(&mem))?;
                    }
                    let png_digest = picture_digest(&dir.join(format!("frame-{frame}.png")))?;
                    if expected["screen"]["rgb_sha256"] != png_digest {
                        expected["stored_png_rgb_sha256"] = json!(png_digest);
                    }
                    if checkpoint.cycle != status.cycle {
                        expected["checkpoint_cycle"] = json!(checkpoint.cycle);
                    }
                    let actual = canonical(cap.observation(), digest(&cap.snapshot.memory()))?;
                    if checkpoint.cycle != status.cycle || expected != actual {
                        return Err(ReplayError::Diverged {
                            frame,
                            expected: Box::new(expected),
                            actual: Box::new(actual),
                        });
                    }
                }
                client.release(&cap.id)?;
            }
        }
        if changes.next().is_some() {
            return Err(ReplayError::Invalid("unconsumed input"));
        }
        Ok(status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_bundle_writes_leave_no_partial_recording() {
        let mut nonce = [0; 16];
        getrandom::fill(&mut nonce).unwrap();
        let parent =
            std::env::temp_dir().join(format!("pocket-test-{:032x}", u128::from_le_bytes(nonce)));
        fs::create_dir(&parent).unwrap();
        let dest = parent.join("recording");
        let failure = publish_bundle(&dest, |stage| {
            write_new(stage.join("frame-1.png"), b"picture")?;
            Err(io::Error::other("simulated write failure").into())
        });
        assert!(matches!(failure, Err(ReplayError::Io(_))));
        assert_eq!(fs::read_dir(&parent).unwrap().count(), 0);
        fs::create_dir(&dest).unwrap();
        assert!(
            publish_bundle(&dest, |stage| {
                write_new(stage.join("replay.json"), b"replacement")?;
                Ok(())
            })
            .is_err()
        );
        assert_eq!(fs::read_dir(&parent).unwrap().count(), 1);
        assert_eq!(fs::read_dir(&dest).unwrap().count(), 0);
        fs::remove_dir(dest).unwrap();
        fs::remove_dir(parent).unwrap();
    }

    #[test]
    fn accepted_replay_shape_is_strict() {
        let fixture = include_str!("../../../compatibility/rgb-pocket/replay.json");
        let mut value: Value = serde_json::from_str(fixture).unwrap();
        serde_json::from_value::<Replay>(value.clone()).unwrap();
        value["extra"] = true.into();
        assert!(serde_json::from_value::<Replay>(value).is_err());
    }
}
