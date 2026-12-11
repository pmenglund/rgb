//! Checked C bridge for the native console. See include/RGBPocket.h.
//! Tokens are never reused. Remove a token before dropping its resource.
#![deny(unsafe_op_in_unsafe_fn)]
use rgb_pocket_session::{
    Client, Error, Request, Session, Snapshot,
    local::{LocalServer, read_regular},
    replay::{Replay, ReplayError, export_digest},
};
use std::{
    collections::HashMap,
    ffi::{CStr, c_char},
    ops::RangeInclusive,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    ptr,
    sync::{
        Arc, LazyLock, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
};

type Checked<T> = Result<T, i32>;
const ARG: i32 = 1;
const CLOSED: i32 = 2;
const FILE: i32 = 3;
const ROM: i32 = 4;
const BUSY: i32 = 5;
const WAIT: i32 = 6;
const REPLAY: i32 = 7;
const FAULT: i32 = 8;
const LIMIT: i32 = 9;
fn code(e: Error) -> i32 {
    match e {
        Error::NotReady => WAIT,
        Error::InvalidRange => ARG,
        Error::Forbidden | Error::InvalidTransition => BUSY,
        Error::InvalidRom(_) => ROM,
        Error::Closed => CLOSED,
        _ => FAULT,
    }
}

fn guard(f: impl FnOnce() -> Checked<()>) -> i32 {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(Ok(())) => 0,
        Ok(Err(code)) => code,
        Err(_) => FAULT,
    }
}

fn token() -> Checked<u64> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.try_update(Ordering::Relaxed, Ordering::Relaxed, |v| v.checked_add(1))
        .map_err(|_| LIMIT)
}
type Table<T> = LazyLock<Mutex<HashMap<u64, Arc<T>>>>;
static GAMES: Table<Mutex<Game>> = LazyLock::new(Default::default);
static IMAGES: Table<Snapshot> = LazyLock::new(Default::default);
fn insert<T>(table: &Table<T>, value: Arc<T>) -> Checked<u64> {
    let mut entries = table.lock().map_err(|_| FAULT)?;
    if entries.len() >= 32 {
        return Err(LIMIT);
    }
    let id = token()?;
    entries.insert(id, value);
    Ok(id)
}
fn get<T>(table: &Table<T>, id: u64) -> Checked<Arc<T>> {
    table
        .lock()
        .map_err(|_| FAULT)?
        .get(&id)
        .cloned()
        .ok_or(CLOSED)
}
fn remove<T>(table: &Table<T>, id: u64) -> Checked<()> {
    let value = table.lock().map_err(|_| FAULT)?.remove(&id).ok_or(CLOSED)?;
    drop(value);
    Ok(())
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct RPStatus {
    frame: u64,
    cycle: u64,
    buttons: u8,
    running: u8,
    manual: u8,
    replay: u8,
    pc: u16,
    faulted: u8,
}
struct Cartridge {
    rom: Vec<u8>,
    descriptor: Option<Vec<u8>>,
    history_seconds: u32,
}
impl Cartridge {
    fn open(&self) -> Checked<Session> {
        Session::open(
            self.rom.clone(),
            self.descriptor.clone(),
            self.history_seconds,
        )
        .map_err(code)
    }
}

struct Console {
    session: Session,
    reader: Client,
    manual: Option<Client>,
    server: Option<LocalServer>,
}
impl Console {
    fn export_window(&self) -> Checked<(String, RangeInclusive<u64>)> {
        let status = self.manual.as_ref().ok_or(BUSY)?.status().map_err(code)?;
        if status.running {
            return Err(BUSY);
        }
        Ok((
            status.identity.run_id.clone(),
            status.earliest.ok_or(WAIT)?..=status.frame,
        ))
    }

    fn export(&self, dir: &Path, run: &str, frames: &[u64]) -> Checked<()> {
        let mut selected = Vec::with_capacity(frames.len());
        for &frame in frames {
            let capture = self.reader.capture(run, Some(frame)).map_err(code)?;
            self.reader.release(&capture.id).map_err(code)?;
            selected.push(capture);
        }
        export_digest(&self.reader, dir, &selected).map_err(|error| match error {
            ReplayError::Io(_) => FILE,
            ReplayError::Session(error) => code(error),
            ReplayError::Invalid(_) => LIMIT,
            ReplayError::Diverged { .. } => FAULT,
        })?;
        Ok(())
    }

    fn command(
        &self,
        op: impl FnOnce(&Client, Request) -> rgb_pocket_session::Result<()>,
    ) -> Checked<()> {
        let c = self.manual.as_ref().ok_or(BUSY)?;
        let identity = c.status().map_err(code)?.identity;
        op(c, Request::new(&identity, format!("local-{}", token()?))).map_err(code)
    }
    fn grant(&mut self) -> Checked<()> {
        let server = self.server.as_ref().ok_or(CLOSED)?;
        let c = self.manual.take().ok_or(BUSY)?;
        let was_running = c.status().map_err(code)?.running;
        c.revoke().map_err(code)?;
        if server.grant().is_err() {
            server.reclaim();
            self.manual = Some(self.session.connect(true).map_err(code)?);
            if was_running {
                self.command(|c, r| c.resume(r).map(drop))?;
            }
            return Err(FILE);
        }
        Ok(())
    }
    fn reclaim(&mut self) -> Checked<()> {
        if self.manual.is_none() {
            self.server.as_ref().ok_or(CLOSED)?.reclaim();
            self.manual = Some(self.session.connect(true).map_err(code)?);
        }
        Ok(())
    }
}

#[derive(Default)]
struct PlaybackState {
    image: Option<Arc<Snapshot>>,
    finished: bool,
    failure: Option<ReplayError>,
}
struct Playback {
    // Dropping the last controller flushes the session on disconnect. Keep
    // the paced replay's lease through the owner's final drain after EOF.
    audio: Option<(Session, Client)>,
    state: Arc<Mutex<PlaybackState>>,
    cancel: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Drop for Playback {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
enum Mode {
    Live(Console),
    Playback(Playback),
}
struct Game {
    cart: Arc<Cartridge>,
    mode: Mode,
}
impl Game {
    fn live(&mut self) -> Checked<&mut Console> {
        match &mut self.mode {
            Mode::Live(console) => Ok(console),
            Mode::Playback(_) => Err(BUSY),
        }
    }
    fn status(&self) -> Checked<(RPStatus, i32)> {
        match &self.mode {
            Mode::Live(c) => {
                let s = c.reader.status().map_err(code)?;
                Ok((
                    RPStatus {
                        frame: s.frame,
                        cycle: s.cycle,
                        buttons: s.buttons,
                        running: s.running.into(),
                        manual: c.manual.is_some().into(),
                        replay: 0,
                        pc: s.pc,
                        faulted: s.fault.is_some().into(),
                    },
                    if s.fault.is_some() { FAULT } else { 0 },
                ))
            }
            Mode::Playback(p) => {
                let s = p.state.lock().map_err(|_| FAULT)?;
                let mut status = RPStatus {
                    replay: 1,
                    running: (!s.finished).into(),
                    ..Default::default()
                };
                if let Some(image) = &s.image {
                    status.frame = image.frame;
                    status.cycle = image.cycle;
                    status.buttons = image.cpu.buttons;
                }
                if let Some(error) = &s.failure {
                    if let ReplayError::Diverged { frame, .. } = error {
                        status.frame = *frame;
                    }
                    return Ok((status, REPLAY));
                }
                Ok((status, 0))
            }
        }
    }
    fn picture(&self) -> Checked<Arc<Snapshot>> {
        match &self.mode {
            Mode::Playback(p) => p.state.lock().map_err(|_| FAULT)?.image.clone().ok_or(WAIT),
            Mode::Live(c) => {
                let status = c.reader.status().map_err(code)?;
                let frame = c
                    .reader
                    .capture(&status.identity.run_id, None)
                    .map_err(code)?;
                c.reader.release(&frame.id).map_err(code)?;
                Ok(frame.snapshot)
            }
        }
    }
}

fn live(id: u64, op: impl FnOnce(&mut Console) -> Checked<()>) -> i32 {
    guard(|| {
        let game = get(&GAMES, id)?;
        let mut game = game.lock().map_err(|_| FAULT)?;
        op(game.live()?)
    })
}

// SAFETY: the C caller supplies a readable NUL-terminated string for the duration of the call.
unsafe fn path(p: *const c_char) -> Checked<PathBuf> {
    if p.is_null() {
        return Err(ARG);
    }
    let s = unsafe { CStr::from_ptr(p) }.to_str().map_err(|_| ARG)?;
    if s.is_empty() {
        return Err(ARG);
    }
    Ok(s.into())
}
fn check<T>(p: *mut T) -> Checked<()> {
    if p.is_null() || !p.is_aligned() {
        Err(ARG)
    } else {
        Ok(())
    }
}

/// # Safety
/// Paths and writable output follow RGBPocket.h. The two optional paths may be null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rp_open(
    rom: *const c_char,
    descriptor: *const c_char,
    dir: *const c_char,
    out: *mut u64,
) -> i32 {
    unsafe { rp_open_with_history(rom, descriptor, dir, 10, out) }
}

#[unsafe(no_mangle)]
pub extern "C" fn rp_max_history_seconds() -> u32 {
    rgb_pocket_session::MAX_HISTORY_SECONDS
}

/// # Safety
/// Same path and output requirements as rp_open.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rp_open_with_history(
    rom: *const c_char,
    descriptor: *const c_char,
    dir: *const c_char,
    history_seconds: u32,
    out: *mut u64,
) -> i32 {
    guard(|| {
        check(out)?;
        if history_seconds > rp_max_history_seconds() {
            return Err(ARG);
        }
        let rom = read_regular(&unsafe { path(rom)? }, rgb_pocket_session::MAX_ROM_BYTES)
            .map_err(|_| FILE)?;
        let descriptor = if descriptor.is_null() {
            None
        } else {
            Some(read_regular(&unsafe { path(descriptor)? }, 65536).map_err(|_| FILE)?)
        };
        let cart = Arc::new(Cartridge {
            rom,
            descriptor,
            history_seconds,
        });
        let session = cart.open()?;
        let reader = session.connect(false).map_err(code)?;
        let manual = Some(session.connect(true).map_err(code)?);
        let server = if dir.is_null() {
            None
        } else {
            Some(LocalServer::bind(&unsafe { path(dir)? }, session.clone()).map_err(|_| FILE)?)
        };
        let mode = Mode::Live(Console {
            session,
            reader,
            manual,
            server,
        });
        let id = insert(&GAMES, Arc::new(Mutex::new(Game { cart, mode })))?;
        unsafe { out.write(id) };
        Ok(())
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn rp_close(id: u64) -> i32 {
    guard(|| remove(&GAMES, id))
}
#[unsafe(no_mangle)]
pub extern "C" fn rp_release(id: u64) -> i32 {
    guard(|| remove(&IMAGES, id))
}
#[unsafe(no_mangle)]
pub extern "C" fn rp_input(id: u64, buttons: u8) -> i32 {
    live(id, |c| {
        c.command(|c, r| c.set_buttons(r, buttons).map(drop))
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn rp_run(id: u64, running: u8) -> i32 {
    live(id, |c| {
        c.command(|c, r| match running {
            0 => c.pause(r).map(drop),
            1 => c.resume(r).map(drop),
            _ => Err(Error::InvalidRange),
        })
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn rp_step(id: u64) -> i32 {
    live(id, |c| {
        c.command(|c, r| {
            let cap = c.step(r)?;
            c.release(&cap.id)
        })
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn rp_grant(id: u64) -> i32 {
    live(id, Console::grant)
}
#[unsafe(no_mangle)]
pub extern "C" fn rp_reclaim(id: u64) -> i32 {
    live(id, Console::reclaim)
}

/// # Safety
/// Supply a writable status as specified in RGBPocket.h.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rp_status(id: u64, out: *mut RPStatus) -> i32 {
    guard(|| {
        check(out)?;
        let (status, error) = get(&GAMES, id)?.lock().map_err(|_| FAULT)?.status()?;
        unsafe { out.write(status) };
        if error == 0 { Ok(()) } else { Err(error) }
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn rp_audio_hz() -> u32 {
    rgb_pocket_session::AUDIO_HZ
}

/// # Safety
/// Supply disjoint storage for capacity i16 samples and one sample count.
/// See RGBPocket.h. All work is serialized off the real-time audio thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rp_drain_audio(
    id: u64,
    samples: *mut i16,
    capacity: usize,
    written: *mut usize,
) -> i32 {
    guard(|| {
        check(samples)?;
        check(written)?;
        if capacity < 2 {
            return Err(ARG);
        }
        let game = get(&GAMES, id)?;
        let game = game.lock().map_err(|_| FAULT)?;
        let session = match &game.mode {
            Mode::Live(c) => Some(&c.session),
            Mode::Playback(p) => p.audio.as_ref().map(|(session, _lease)| session),
        };
        let pcm = match session {
            Some(s) => s.drain_audio(capacity).map_err(code)?,
            None => Vec::new(),
        };
        unsafe {
            ptr::copy_nonoverlapping(pcm.as_ptr(), samples, pcm.len());
            written.write(pcm.len());
        }
        Ok(())
    })
}

/// # Safety
/// Supply writable token storage as specified in RGBPocket.h.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rp_capture(id: u64, out: *mut u64) -> i32 {
    guard(|| {
        check(out)?;
        let picture = get(&GAMES, id)?.lock().map_err(|_| FAULT)?.picture()?;
        let token = insert(&IMAGES, picture)?;
        unsafe { out.write(token) };
        Ok(())
    })
}
/// # Safety
/// Supply separate writable storage for capacity bytes and one frame number.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rp_copy(id: u64, rgb: *mut u8, capacity: usize, frame: *mut u64) -> i32 {
    guard(|| {
        check(frame)?;
        check(rgb)?;
        let image = get(&IMAGES, id)?;
        if capacity < image.pixels.len() {
            return Err(ARG);
        }
        unsafe {
            ptr::copy_nonoverlapping(image.pixels.as_ptr(), rgb, image.pixels.len());
            frame.write(image.frame);
        }
        Ok(())
    })
}

/// # Safety
/// Supply separate writable storage for two frame numbers per RGBPocket.h.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rp_export_bounds(id: u64, first: *mut u64, last: *mut u64) -> i32 {
    live(id, |console| {
        check(first)?;
        check(last)?;
        let (_, window) = console.export_window()?;
        unsafe {
            first.write(*window.start());
            last.write(*window.end());
        }
        Ok(())
    })
}

/// # Safety
/// Supply the directory and a readable array of count frame numbers per RGBPocket.h.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rp_export_replay(
    id: u64,
    dir: *const c_char,
    frames: *const u64,
    count: usize,
) -> i32 {
    live(id, |console| {
        let directory = unsafe { path(dir)? };
        let (run, window) = console.export_window()?;
        if frames.is_null()
            || !frames.is_aligned()
            || count == 0
            || count as u64 > window.end() - window.start() + 1
        {
            return Err(ARG);
        }
        // The paused history bounds also cap the length of the caller's slice.
        let frames = unsafe { std::slice::from_raw_parts(frames, count) };
        if !frames.iter().all(|n| window.contains(n)) || frames.windows(2).any(|p| p[0] >= p[1]) {
            return Err(ARG);
        }
        console.export(&directory, &run, frames)
    })
}

/// # Safety
/// Supply a readable replay directory path and writable token storage per RGBPocket.h.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rp_replay(
    source: u64,
    dir: *const c_char,
    paced: u8,
    out: *mut u64,
) -> i32 {
    guard(|| {
        check(out)?;
        if paced > 1 {
            return Err(ARG);
        }
        let directory = unsafe { path(dir)? };
        let cart = get(&GAMES, source)?.lock().map_err(|_| FAULT)?.cart.clone();
        let replay = Replay::load(&directory).map_err(|_| REPLAY)?;
        let session = cart.open()?;
        let client = replay.controller(&session).map_err(|_| REPLAY)?;
        let audio = (paced != 0).then(|| (session, client.clone()));
        let state = Arc::new(Mutex::new(PlaybackState::default()));
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = state.clone();
        let stop = cancel.clone();
        let worker = thread::Builder::new()
            .name("pocket-replay".into())
            .spawn(move || {
                let result = catch_unwind(AssertUnwindSafe(|| {
                    replay.drive(client, paced != 0, &directory, stop, |c| {
                        progress.lock().unwrap().image = Some(c.snapshot.clone());
                    })
                }));
                let mut s = progress.lock().unwrap_or_else(|e| e.into_inner());
                s.finished = true;
                s.failure = result
                    .unwrap_or(Err(ReplayError::Invalid("replay worker stopped")))
                    .err();
            })
            .map_err(|_| FAULT)?;
        let mode = Mode::Playback(Playback {
            audio,
            state,
            cancel,
            worker: Some(worker),
        });
        let id = insert(&GAMES, Arc::new(Mutex::new(Game { cart, mode })))?;
        unsafe { out.write(id) };
        Ok(())
    })
}

/// # Safety
/// Supply a readable output path per RGBPocket.h.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rp_save_difference(id: u64, destination: *const c_char) -> i32 {
    guard(|| {
        let dest = unsafe { path(destination)? };
        let handle = get(&GAMES, id)?;
        let game = handle.lock().map_err(|_| FAULT)?;
        let Mode::Playback(playback) = &game.mode else {
            return Err(BUSY);
        };
        let state = playback.state.lock().map_err(|_| FAULT)?;
        let Some(error @ ReplayError::Diverged { .. }) = &state.failure else {
            return Err(WAIT);
        };
        error.save_difference(&dest).map_err(|_| FILE)
    })
}
