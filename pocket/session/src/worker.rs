use crate::{history::HistoryFrame, *};
use rgb_emulator::{CGB_ENTRY, DMG_ENTRY, FRAME_CYCLES, Machine, StopReason};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

static NEXT: AtomicU64 = AtomicU64::new(1);
fn id(kind: &str) -> String {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("{kind}-{:x}-{time:x}-{n:x}", std::process::id())
}

type Job = Box<dyn FnOnce(&mut Worker) + Send>;
#[derive(Clone)]
pub struct Session {
    // Autosave must never join the worker queue behind an in-flight
    // controller step. Publish an immutable generation after each advance.
    battery: Option<Arc<Mutex<CommittedSave>>>,
    tx: mpsc::SyncSender<Job>,
    pub id: String,
}
#[derive(Clone)]
pub struct Client(Arc<Connection>);
struct Connection {
    session: Session,
    id: String,
    revoked: Arc<AtomicBool>,
}

#[derive(Clone, Debug)]
pub struct Request {
    pub session: String,
    pub run: String,
    pub id: String,
}
impl Request {
    pub fn new(identity: &Identity, id: impl Into<String>) -> Self {
        Self {
            session: identity.session_id.clone(),
            run: identity.run_id.clone(),
            id: id.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct FrameInfo {
    pub frame: u64,
    pub cycle: u64,
    pub buttons: u8,
    pub game: Game,
}
#[derive(Debug, Serialize)]
pub struct History {
    pub earliest: u64,
    pub latest: u64,
    pub frames: Vec<FrameInfo>,
}
#[derive(Debug, Serialize)]
pub struct InputPage {
    pub profile: Profile,
    pub run_id: String,
    pub initial_state_sha256: String,
    pub inputs: Vec<Input>,
    pub last_cycle: Option<u64>,
}

// Keep old IDs as compact tombstones after their replies expire. A stale ID
// must never become executable again. The run limit accommodates the maximum
// replay length with one input change and one step per frame.
const MAX_REQUESTS: usize = 2_100_000;
const RECENT_REPLIES: usize = 128;
// Limit unshared frame allocations even for a ROM that changes every page
// and pixel every frame. Reject a longer requested window up front.
const HISTORY_CAP: usize = 1200;
pub const MAX_HISTORY_SECONDS: u32 = ((HISTORY_CAP as u64 - 1) * FRAME_CYCLES / CLOCK) as u32;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Operation {
    Buttons(u8),
    Pause,
    Resume,
    Reset,
    Step(u64),
}

#[derive(Clone)]
enum Reply {
    State(Status),
    Pin(Capture),
}

struct Receipt {
    key: [u8; 32],
    client: String,
    op: Operation,
    result: Result<Reply>,
}

struct Worker {
    battery: Option<Arc<Mutex<CommittedSave>>>,
    m: Machine,
    inspection: std::result::Result<inspection::Inspection, &'static str>,
    identity: Arc<Identity>,
    initial: String,
    running: bool,
    deadline: Instant,
    queued: u8,
    inputs: Vec<Input>,
    window: u64,
    history: VecDeque<HistoryFrame>,
    pins: HashMap<String, HashMap<String, Arc<Snapshot>>>,
    seen: HashSet<[u8; 32]>,
    receipts: VecDeque<Receipt>,
    steps: HashMap<[u8; 32], (u64, Capture)>,
    controller: Option<(String, Arc<AtomicBool>)>,
    fault: Option<String>,
}

/// A complete, immutable image for the trusted local save owner.
pub type CommittedSave = (u64, Arc<[u8; SAVE_RAM_BYTES]>);

fn initial_state(profile: &Profile) -> String {
    let startup: serde_json::Value =
        serde_json::from_str(include_str!("../../../reference/rgb-pocket.json")).unwrap();
    let mode = if profile.system == "CGB" {
        "cgb_startup"
    } else {
        "startup"
    };
    digest(&serde_json::to_vec(&(profile, &startup[mode])).unwrap())
}

impl Session {
    pub fn open(rom: Vec<u8>, descriptor: Option<Vec<u8>>, seconds: u32) -> Result<Self> {
        Self::open_with_save(rom, descriptor, seconds, None)
    }

    pub fn open_with_save(
        rom: Vec<u8>,
        descriptor: Option<Vec<u8>>,
        seconds: u32,
        save: Option<&[u8]>,
    ) -> Result<Self> {
        Self::open_with_id_and_save(rom, descriptor, seconds, id("session"), save)
    }
    pub(crate) fn open_with_id(
        rom: Vec<u8>,
        descriptor: Option<Vec<u8>>,
        seconds: u32,
        session_id: String,
    ) -> Result<Self> {
        Self::open_with_id_and_save(rom, descriptor, seconds, session_id, None)
    }

    fn open_with_id_and_save(
        rom: Vec<u8>,
        descriptor: Option<Vec<u8>>,
        seconds: u32,
        session_id: String,
        save: Option<&[u8]>,
    ) -> Result<Self> {
        if seconds > MAX_HISTORY_SECONDS {
            return Err(Error::InvalidRange);
        }
        // Keep dual-mode games on the established DMG path.
        let color = rom.get(0x143).is_some_and(|v| v & 0xc0 == 0xc0);
        let entry = if color { CGB_ENTRY } else { DMG_ENTRY };
        let rom_sha256 = digest(&rom);
        let mut m = Machine::load(rom, entry).map_err(Error::InvalidRom)?;
        if let Some(bytes) = save {
            m.import_save_ram(bytes).map_err(Error::InvalidSave)?;
        }
        let profile = Profile {
            version: 1,
            rom_sha256,
            descriptor_sha256: descriptor.as_deref().map(digest),
            engine_revision: REVISION.into(),
            system: if color { "CGB" } else { "DMG" }.into(),
            startup_profile: entry.into(),
            initial_save_sha256: m.save_ram().map(digest),
        };
        let mut inspection =
            inspection::Inspection::parse(descriptor.as_deref(), &profile.rom_sha256);
        if let Ok(layout) = &mut inspection {
            layout.attach(&mut m);
        }
        let (tx, rx) = mpsc::sync_channel(64);
        let battery = m.committed_save().map(|image| Arc::new(Mutex::new(image)));
        let session = Self {
            tx,
            id: session_id,
            battery: battery.clone(),
        };
        let identity = Arc::new(Identity {
            session_id: session.id.clone(),
            run_id: id("run"),
            profile,
        });
        let initial = initial_state(&identity.profile);
        let worker = Worker {
            battery,
            inspection,
            m,
            identity,
            initial,
            running: false,
            deadline: Instant::now(),
            queued: 0,
            inputs: vec![],
            window: CLOCK * u64::from(seconds),
            history: VecDeque::new(),
            pins: HashMap::new(),
            seen: HashSet::new(),
            receipts: VecDeque::new(),
            steps: HashMap::new(),
            controller: None,
            fault: None,
        };
        thread::Builder::new()
            .name("rgb-pocket".into())
            .spawn(move || worker.run(rx))
            .map_err(|_| Error::Closed)?;
        Ok(session)
    }

    fn call<T: Send + 'static>(
        &self,
        f: impl FnOnce(&mut Worker) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let (tx, rx) = mpsc::sync_channel(1);
        self.tx
            .send(Box::new(move |worker| {
                let _ = tx.send(f(worker));
            }))
            .map_err(|_| Error::Closed)?;
        rx.recv().map_err(|_| Error::Closed)?
    }

    /// Destructive, bounded read for the local playback owner. Stepping is
    /// also supported for offline tests and paced replays. No audio device
    /// or reader is required to advance the machine.
    pub fn drain_audio(&self, capacity: usize) -> Result<Vec<i16>> {
        if capacity < 2 {
            return Err(Error::InvalidRange);
        }
        self.call(move |worker| {
            let mut samples = vec![0; capacity.min(AUDIO_QUEUE_FRAMES * 2)];
            let count = worker.m.drain_audio(&mut samples);
            samples.truncate(count);
            Ok(samples)
        })
    }

    /// Query the retained save transaction without performing filesystem I/O.
    /// This local API is intentionally absent from the MCP endpoint.
    pub fn committed_save(&self) -> Result<Option<CommittedSave>> {
        self.battery
            .as_ref()
            .map(|battery| {
                battery
                    .lock()
                    .map(|image| image.clone())
                    .map_err(|_| Error::Closed)
            })
            .transpose()
    }

    pub fn connect(&self, control: bool) -> Result<Client> {
        let id = id("client");
        let revoked = Arc::new(AtomicBool::new(false));
        if control {
            let owner = (id.clone(), revoked.clone());
            self.call(move |w| {
                if w.controller.is_some() {
                    return Err(Error::Forbidden);
                }
                w.controller = Some(owner);
                Ok(())
            })?;
        }
        Ok(Client(Arc::new(Connection {
            session: self.clone(),
            id,
            revoked,
        })))
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.revoked.store(true, Ordering::Release);
        let id = self.id.clone();
        let _ = self.session.call(move |w| {
            w.disconnect(&id);
            Ok(())
        });
    }
}

impl Worker {
    fn run(mut self, rx: mpsc::Receiver<Job>) {
        loop {
            if self.running {
                let now = Instant::now();
                if now >= self.deadline {
                    let start = self.m.cycles();
                    let lease = self.controller.as_ref().map(|(_, flag)| flag.clone());
                    let result = self.advance(FRAME_CYCLES, || {
                        lease
                            .as_ref()
                            .is_none_or(|flag| flag.load(Ordering::Acquire))
                    });
                    if let Err(Error::Interrupted { reason, .. }) = result {
                        self.running = reason == StopReason::NoCompletedFrame;
                    }
                    self.deadline +=
                        Duration::from_secs_f64((self.m.cycles() - start) as f64 / CLOCK as f64);
                    // Service queued readers even when emulation is behind schedule.
                    match rx.try_recv() {
                        Ok(job) => job(&mut self),
                        Err(mpsc::TryRecvError::Disconnected) => break,
                        Err(mpsc::TryRecvError::Empty) => {}
                    }
                    continue;
                }
                match rx.recv_timeout(self.deadline - now) {
                    Ok(job) => job(&mut self),
                    Err(mpsc::RecvTimeoutError::Timeout) => continue,
                    Err(_) => break,
                }
            } else if let Ok(job) = rx.recv() {
                job(&mut self)
            } else {
                break;
            }
        }
    }

    fn execute(
        &mut self,
        client: &str,
        op: Operation,
        cancel: impl FnMut() -> bool,
    ) -> Result<Reply> {
        match op {
            Operation::Reset => {
                self.m.reset();
                if let Ok(layout) = &mut self.inspection {
                    layout.attach(&mut self.m);
                }
                self.running = false;
                self.queued = 0;
                self.fault = None;
                let identity = Arc::make_mut(&mut self.identity);
                identity.run_id = id("run");
                identity.profile.initial_save_sha256 = self.m.save_ram().map(digest);
                self.initial = initial_state(&identity.profile);
                self.history.clear();
                self.pins.clear();
                self.inputs.clear();
                self.seen.clear();
                self.steps.clear();
                self.receipts.clear();
            }
            _ if self.fault.is_some() => return Err(Error::InvalidTransition),
            Operation::Buttons(buttons) => self.queued = buttons,
            Operation::Pause if self.running => {
                self.m.discard_audio();
                self.running = false;
            }
            Operation::Resume if !self.running => {
                self.m.discard_audio();
                self.running = true;
                self.deadline = Instant::now();
            }
            Operation::Step(budget) if !self.running => {
                self.check_pin(client)?;
                let frame = self.advance(budget, cancel)?;
                return Ok(Reply::Pin(self.pin(client.to_owned(), frame)));
            }
            _ => return Err(Error::InvalidTransition),
        }
        Ok(Reply::State(self.status()))
    }

    fn disconnect(&mut self, client: &str) {
        self.pins.remove(client);
        if self
            .controller
            .as_ref()
            .is_some_and(|(owner, _)| owner == client)
        {
            self.controller = None;
            self.m.discard_audio();
            self.running = false;
            self.queued = 0;
            self.steps.clear();
            if self.m.buttons() != 0 {
                self.m.set_buttons(0);
                self.record_input(self.m.cycles(), self.m.frames());
            }
        }
    }

    fn status(&self) -> Status {
        Status {
            identity: self.identity.clone(),
            running: self.running,
            display_enabled: self.m.display_enabled(),
            frame: self.m.frames(),
            cycle: self.m.cycles(),
            pc: self.m.registers().pc,
            buttons: self.m.buttons(),
            queued: self.queued,
            earliest: self.history.front().map(HistoryFrame::frame),
            fault: self.fault.clone(),
        }
    }

    fn record_input(&mut self, cycle: u64, boundary: u64) {
        // Coalesce a handoff and a new mask before the same machine cycle.
        if self.inputs.last().is_some_and(|i| i.cycle == cycle) {
            self.inputs.pop();
        }
        if self.inputs.last().is_none_or(|i| i.buttons != self.queued) {
            self.inputs.push(Input {
                cycle,
                boundary,
                buttons: self.queued,
            });
        }
    }

    fn advance(&mut self, budget: u64, mut cancel: impl FnMut() -> bool) -> Result<Arc<Snapshot>> {
        if !(self.m.cycle_width()..=STEP_BUDGET).contains(&budget) {
            return Err(Error::InvalidRange);
        }
        let cycle = self.m.cycles();
        let boundary = self.m.frames();
        let outcome = self.m.advance(self.queued, budget, &mut cancel);
        // A completed transaction also survives a later fault or cancellation.
        if let Some(battery) = &self.battery {
            *battery.lock().map_err(|_| Error::Closed)? =
                self.m.committed_save().ok_or(Error::Closed)?;
        }
        if self.m.cycles() > cycle {
            self.record_input(cycle, boundary);
        }
        let now = self.m.cycles();
        while self.history.len() > 1 && now - self.history[0].cycle() > self.window {
            self.history.pop_front();
        }
        if let Err(err) = outcome {
            self.running = false;
            if let StopReason::Fault(fault) = err.reason {
                self.fault = Some(format!("{fault:?}"))
            }
            return Err(Error::Interrupted {
                reason: err.reason,
                elapsed: err.elapsed,
                status: Box::new(self.status()),
            });
        }
        let writes = self.m.take_writes();
        let game = match &mut self.inspection {
            Ok(layout) => layout.observe(self.m.frames(), self.m.cycles(), &writes),
            Err(reason) => Game::unavailable(reason),
        };
        let snapshot = Arc::new(Snapshot::new(
            &self.m,
            self.identity.clone(),
            self.history.back().map(HistoryFrame::latest),
            game,
            writes,
        ));
        let previous = if self.window == 0 {
            None
        } else {
            self.history.back_mut()
        };
        let entry = HistoryFrame::new(snapshot.clone(), previous);
        self.history.push_back(entry);
        while self.history.len() > HISTORY_CAP || now - self.history[0].cycle() > self.window {
            self.history.pop_front();
        }
        Ok(snapshot)
    }

    fn check_pin(&self, client: &str) -> Result<()> {
        if self.pins.get(client).is_some_and(|p| p.len() >= PIN_LIMIT) {
            Err(Error::PinLimit)
        } else {
            Ok(())
        }
    }
    fn pin(&mut self, client: String, snapshot: Arc<Snapshot>) -> Capture {
        let id = id("capture");
        self.pins
            .entry(client)
            .or_default()
            .insert(id.clone(), snapshot.clone());
        Capture { id, snapshot }
    }
}

impl Client {
    pub(crate) fn same_connection(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
    fn query<T: Send + 'static>(
        &self,
        run: &str,
        f: impl FnOnce(&mut Worker, String) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let client = self.0.id.clone();
        let run = run.to_owned();
        let revoked = self.0.revoked.clone();
        self.0.session.call(move |w| {
            if revoked.load(Ordering::Acquire) {
                return Err(Error::Forbidden);
            }
            if w.identity.run_id != run {
                return Err(Error::StaleRun);
            }
            f(w, client)
        })
    }

    fn control(
        &self,
        req: Request,
        op: Operation,
        mut cancelled: impl FnMut() -> bool + Send + 'static,
    ) -> Result<Reply> {
        if req.session != self.0.session.id {
            return Err(Error::WrongSession);
        }
        if req.id.is_empty() || req.id.len() > 128 {
            return Err(Error::InvalidRange);
        }
        let revoked = self.0.revoked.clone();
        self.query(&req.run, move |w, client| {
            if w.controller
                .as_ref()
                .is_none_or(|(owner, _)| owner != &client)
            {
                return Err(Error::Forbidden);
            }
            let key: [u8; 32] = Sha256::digest(req.id.as_bytes()).into();
            if w.seen.contains(&key) {
                if let Some((budget, id)) = w.steps.get(&key) {
                    return if op == Operation::Step(*budget) {
                        Ok(Reply::Pin(id.clone()))
                    } else {
                        Err(Error::DuplicateRequest)
                    };
                }
                let receipt = w
                    .receipts
                    .iter()
                    .find(|r| r.key == key && r.client == client && r.op == op)
                    .ok_or(Error::DuplicateRequest)?;
                return receipt.result.clone();
            }
            if op != Operation::Reset && w.seen.len() >= MAX_REQUESTS {
                return Err(Error::RequestLimit);
            }
            let result = w.execute(&client, op, || {
                revoked.load(Ordering::Acquire) || cancelled()
            });
            if op == Operation::Reset && result.is_ok() {
                return result;
            }
            w.seen.insert(key);
            if let (Operation::Step(budget), Ok(Reply::Pin(id))) = (op, &result) {
                w.steps.insert(key, (budget, id.clone()));
            } else {
                if w.receipts.len() == RECENT_REPLIES {
                    w.receipts.pop_front();
                }
                w.receipts.push_back(Receipt {
                    key,
                    client,
                    op,
                    result: result.clone(),
                });
            }
            result
        })
    }
    fn state_change(&self, req: Request, op: Operation) -> Result<Status> {
        let Reply::State(s) = self.control(req, op, || false)? else {
            unreachable!()
        };
        Ok(s)
    }

    pub fn status(&self) -> Result<Status> {
        let revoked = self.0.revoked.clone();
        self.0.session.call(move |w| {
            if revoked.load(Ordering::Acquire) {
                Err(Error::Forbidden)
            } else {
                Ok(w.status())
            }
        })
    }
    pub fn revoke(&self) -> Result<()> {
        self.0.revoked.store(true, Ordering::Release);
        let client = self.0.id.clone();
        self.0.session.call(move |w| {
            w.disconnect(&client);
            Ok(())
        })
    }
    pub fn set_buttons(&self, req: Request, buttons: u8) -> Result<Status> {
        self.state_change(req, Operation::Buttons(buttons))
    }
    pub fn pause(&self, req: Request) -> Result<Status> {
        self.state_change(req, Operation::Pause)
    }
    pub fn resume(&self, req: Request) -> Result<Status> {
        self.state_change(req, Operation::Resume)
    }
    pub fn reset(&self, req: Request) -> Result<Status> {
        self.state_change(req, Operation::Reset)
    }
    pub fn step(&self, req: Request) -> Result<Capture> {
        self.step_with(req, STEP_BUDGET, Arc::default())
    }
    pub fn step_with(&self, req: Request, budget: u64, cancel: Arc<AtomicBool>) -> Result<Capture> {
        let Reply::Pin(capture) = self.control(req, Operation::Step(budget), move || {
            cancel.load(Ordering::Relaxed)
        })?
        else {
            unreachable!()
        };
        Ok(capture)
    }
    pub fn capture(&self, run: &str, frame: Option<u64>) -> Result<Capture> {
        self.query(run, move |w, client| {
            let latest = w.history.back().ok_or(Error::NotReady)?.frame();
            let earliest = w.history[0].frame();
            let n = frame.unwrap_or(latest);
            if n < earliest {
                return Err(Error::FrameEvicted { earliest, latest });
            }
            if n > latest {
                return Err(Error::NotReady);
            }
            w.check_pin(&client)?;
            Ok(w.pin(client, w.history[(n - earliest) as usize].capture()))
        })
    }
    pub fn pinned(&self, id: &str) -> Result<Arc<Snapshot>> {
        self.access_pin(id, false)
    }
    pub fn release(&self, id: &str) -> Result<()> {
        self.access_pin(id, true).map(drop)
    }
    fn access_pin(&self, id: &str, release: bool) -> Result<Arc<Snapshot>> {
        let client = self.0.id.clone();
        let id = id.to_owned();
        let revoked = self.0.revoked.clone();
        self.0.session.call(move |w| {
            if revoked.load(Ordering::Acquire) {
                return Err(Error::CaptureExpired);
            }
            let pins = w.pins.get_mut(&client).ok_or(Error::CaptureExpired)?;
            if release {
                w.steps.retain(|_, (_, p)| p.id != id);
                pins.remove(&id)
            } else {
                pins.get(&id).cloned()
            }
            .ok_or(Error::CaptureExpired)
        })
    }
    pub fn history(&self, run: &str, first: u64, last: u64, limit: usize) -> Result<History> {
        if first == 0 || first > last || !(1..=PAGE_LIMIT).contains(&limit) {
            return Err(Error::InvalidRange);
        }
        self.query(run, move |w, _| {
            let latest = w.history.back().ok_or(Error::NotReady)?.frame();
            let earliest = w.history[0].frame();
            let frames = w
                .history
                .iter()
                .filter(|s| (first..=last).contains(&s.frame()))
                .take(limit)
                .map(HistoryFrame::info)
                .collect();
            Ok(History {
                earliest,
                latest,
                frames,
            })
        })
    }
    pub fn inputs(&self, run: &str, from: u64, limit: usize) -> Result<InputPage> {
        if !(1..=PAGE_LIMIT).contains(&limit) {
            return Err(Error::InvalidRange);
        }
        self.query(run, move |w, _| {
            let start = w.inputs.partition_point(|i| i.cycle < from);
            let inputs = w.inputs[start..]
                .iter()
                .take(limit)
                .cloned()
                .collect::<Vec<_>>();
            Ok(InputPage {
                profile: w.identity.profile.clone(),
                run_id: w.identity.run_id.clone(),
                initial_state_sha256: w.initial.clone(),
                last_cycle: inputs.last().map(|i| i.cycle),
                inputs,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_a_window_that_exceeds_the_snapshot_ceiling() {
        assert!(matches!(
            Session::open(vec![], None, MAX_HISTORY_SECONDS + 1),
            Err(Error::InvalidRange)
        ));
        assert_eq!(MAX_HISTORY_SECONDS, 20);
    }

    #[test]
    fn reclaim_interrupts_an_executing_lcd_off_step() {
        let mut rom = vec![0; 32768];
        rom[0x100..0x105].copy_from_slice(&[0xaf, 0xe0, 0x40, 0x18, 0xfe]);
        rom[0x14d] = 0xe7;
        check_step_revocation(rom, false);
    }

    #[test]
    fn battery_snapshot_does_not_wait_for_executing_step() {
        let mut rom = vec![0; 512 * 1024];
        rom[0x100..0x105].copy_from_slice(&[0xaf, 0xe0, 0x40, 0x18, 0xfe]);
        rom[0x143] = 0xc0;
        rom[0x147..0x14a].copy_from_slice(&[0x1b, 4, 2]);
        rom[0x14d] = rom[0x134..=0x14c]
            .iter()
            .fold(0u8, |s, &b| s.wrapping_sub(b).wrapping_sub(1));
        let sum = rom.iter().fold(0u16, |s, &b| s.wrapping_add(u16::from(b)));
        rom[0x14e..0x150].copy_from_slice(&sum.to_be_bytes());
        check_step_revocation(rom, true);
    }

    fn check_step_revocation(rom: Vec<u8>, battery: bool) {
        let session = Session::open(rom, None, 10).unwrap();
        let client = session.connect(true).unwrap();
        let i = client.status().unwrap().identity;
        client.set_buttons(Request::new(&i, "hold"), 1).unwrap();
        let (started, ready) = mpsc::sync_channel(1);
        let revoked = client.0.revoked.clone();
        let mut polls = 0;
        thread::scope(|scope| {
            let step = scope.spawn(|| {
                client.control(
                    Request::new(&i, "step"),
                    Operation::Step(STEP_BUDGET),
                    move || {
                        polls += 1;
                        if polls == 10 {
                            started.send(()).unwrap();
                            let deadline = Instant::now() + Duration::from_secs(2);
                            while !revoked.load(Ordering::Acquire) {
                                assert!(Instant::now() < deadline);
                                thread::yield_now();
                            }
                        }
                        false
                    },
                )
            });
            ready.recv_timeout(Duration::from_secs(2)).unwrap();
            // The step is blocked until revoke. A queued autosave would deadlock here.
            assert_eq!(
                session.committed_save().unwrap().map(|s| s.0),
                battery.then_some(0)
            );
            client.revoke().unwrap();
            let Err(Error::Interrupted {
                reason: StopReason::Cancelled,
                status,
                elapsed,
            }) = step.join().unwrap()
            else {
                panic!("lease loss must cancel the executing step")
            };
            assert!(!status.display_enabled && !status.running);
            assert!(elapsed > 0 && elapsed < FRAME_CYCLES);
            let fresh = session.connect(true).unwrap().status().unwrap();
            assert_eq!(fresh.cycle, elapsed);
            assert_eq!(
                (fresh.frame, fresh.buttons, fresh.queued, fresh.running),
                (0, 0, 0, false)
            );
        });
    }

    #[test]
    fn revocation_invalidates_already_queued_control_before_execution() {
        let mut rom = vec![0; 32768];
        rom[0x14d] = 0xe7;
        let session = Session::open(rom, None, 10).unwrap();
        let mut client = session.connect(true).unwrap();
        let observer = session.connect(false).unwrap();
        let initial = observer.status().unwrap();
        // Hold the actual jobs between submission and execution, without
        // relying on thread scheduling or blocking the machine thread.
        let (tx, pending) = mpsc::sync_channel(2);
        Arc::get_mut(&mut client.0).unwrap().session.tx = tx;
        let request = Request::new(&initial.identity, "queued");
        thread::scope(|scope| {
            let input = scope.spawn(|| client.set_buttons(request, 8));
            let job = pending.recv_timeout(Duration::from_secs(2)).unwrap();
            let revoke = scope.spawn(|| client.revoke());
            let disconnect = pending.recv_timeout(Duration::from_secs(2)).unwrap();
            session.tx.send(job).unwrap();
            session.tx.send(disconnect).unwrap();
            assert_eq!(input.join().unwrap(), Err(Error::Forbidden));
            revoke.join().unwrap().unwrap();
        });
        Arc::get_mut(&mut client.0).unwrap().session = session;
        assert_eq!(observer.status().unwrap(), initial);
    }

    #[test]
    fn cancellation_after_execution_preserves_the_actual_input_and_cycle() {
        let mut rom = vec![0; 32768];
        rom[0x100..0x102].copy_from_slice(&[0x18, 0xfe]);
        rom[0x14d] = 0xe7;
        let session = Session::open(rom, None, 10).unwrap();
        let client = session.connect(true).unwrap();
        let i = client.status().unwrap().identity;
        client.set_buttons(Request::new(&i, "hold"), 1).unwrap();
        let err = session
            .call(|w| {
                let mut polls = 0;
                w.advance(FRAME_CYCLES, || {
                    polls += 1;
                    polls == 4
                })
            })
            .unwrap_err();
        let Error::Interrupted {
            reason,
            elapsed,
            status,
        } = err
        else {
            panic!("missing cancellation")
        };
        assert_eq!(reason, StopReason::Cancelled);
        assert_eq!(
            (elapsed, status.cycle, status.frame, status.buttons),
            (36, 36, 0, 1)
        );
        assert!(!status.running);
        client.set_buttons(Request::new(&i, "release"), 0).unwrap();
        let frame = client.step(Request::new(&i, "continue")).unwrap();
        assert_eq!(frame.snapshot.cycle, FRAME_CYCLES);
        assert_eq!(
            client.inputs(&i.run_id, 0, 10).unwrap().inputs,
            [
                Input {
                    boundary: 0,
                    cycle: 0,
                    buttons: 1
                },
                Input {
                    boundary: 0,
                    cycle: 36,
                    buttons: 0
                }
            ]
        );
    }
}
