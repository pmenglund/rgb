// SPDX-License-Identifier: MIT
//! The Linux window uses the system SDL2 ABI. Dynamic loading keeps SDL
//! optional for headless tests, installation and cartridge previews.
use crate::{
    common::*,
    launch,
    scenario::{self, Layout},
};
use anyhow::{ensure, Context, Result};
use libloading::Library;
use rustix::fs::{flock, FlockOperation};
use std::{
    ffi::{c_char, c_void},
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    ptr::null_mut,
    sync::atomic::Ordering,
    time::{Duration, Instant},
};
type Handle = *mut c_void;
#[repr(C)]
struct AudioSpec {
    freq: i32,
    format: u16,
    channels: u8,
    silence: u8,
    samples: u16,
    padding: u16,
    size: u32,
    callback: Option<unsafe extern "C" fn(Handle, *mut u8, i32)>,
    userdata: Handle,
}
fn library() -> Result<Library> {
    let name = if cfg!(target_os = "macos") {
        "/opt/homebrew/lib/libSDL2.dylib"
    } else {
        "libSDL2-2.0.so.0"
    };
    // SAFETY: use the platform's SDL2 library, never a path from the game.
    unsafe { Library::new(name) }.context("install the SDL2 runtime or use rgb play --pyboy")
}
pub fn available() -> Result<String> {
    library()?;
    Ok("SDL2".into())
}
struct Screen(PathBuf, File);
impl Drop for Screen {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
        let _ = flock(&self.1, FlockOperation::Unlock);
    }
}
fn keys(state: &[u8]) -> u8 {
    // SDL scancodes in JOYP bit order, X = A, Z = B.
    [79, 80, 82, 81, 27, 29, 42, 40]
        .iter()
        .enumerate()
        .fold(0, |m, (i, &k)| m | ((state[k] != 0) as u8) << i)
}
fn commit(p: &Path, bytes: &[u8]) -> Result<()> {
    ensure!(
        bytes.len() == rgb_emulator::SAVE_RAM_BYTES && !p.is_symlink(),
        "invalid battery file"
    );
    let mut f = tempfile::NamedTempFile::new_in(p.parent().unwrap())?;
    f.write_all(bytes)?;
    f.as_file().sync_all()?;
    f.persist(p)?;
    Ok(())
}
pub fn play(path: &Path) -> Result<()> {
    let data = read(path, rgb_emulator::MAX_ROM_BYTES as u64)?;
    let layout = exists(&path.with_extension("inspect.json"))?
        .then(|| Layout::load(path, &data))
        .transpose()?;
    let mut machine = scenario::machine(data)?;
    let dir = Path::new("target/rgb-emulator");
    ensure!(
        !dir.is_symlink() && !Path::new("target").is_symlink(),
        "symlinked output"
    );
    fs::create_dir_all(dir)?;
    let fd = File::open(dir)?;
    flock(&fd, FlockOperation::NonBlockingLockExclusive).context("player already running")?;
    let screen = Screen(dir.join("screen.png"), fd);
    if exists(&screen.0)? {
        fs::remove_file(&screen.0)?
    }
    let mut save = path.as_os_str().to_owned();
    save.push(".ram");
    let save = PathBuf::from(save);
    let battery = layout.is_none() && machine.save_ram().is_some();
    if battery && exists(&save)? {
        machine.import_save_ram(&read(&save, 8192)?)?
    }
    let stop = launch::interrupted()?;
    let mut generation = 0;
    let mut next = Instant::now();
    let mut frame = 0;
    let lib = library()?;
    // SAFETY: these signatures follow the SDL2 C ABI. The library outlives
    // all pointers. SDL is called on this thread only. Quit releases the video
    // objects and queued audio even on early returns.
    unsafe {
        macro_rules! bind {
            ($name:literal,$ty:ty) => {
                *lib.get::<$ty>($name)?
            };
        }
        let init = bind!("SDL_Init", unsafe extern "C" fn(u32) -> i32);
        let quit = bind!("SDL_Quit", unsafe extern "C" fn());
        let create = bind!(
            "SDL_CreateWindow",
            unsafe extern "C" fn(*const c_char, i32, i32, i32, i32, u32) -> Handle
        );
        let renderer = bind!(
            "SDL_CreateRenderer",
            unsafe extern "C" fn(Handle, i32, u32) -> Handle
        );
        let texture = bind!(
            "SDL_CreateTexture",
            unsafe extern "C" fn(Handle, u32, i32, i32, i32) -> Handle
        );
        let update = bind!(
            "SDL_UpdateTexture",
            unsafe extern "C" fn(Handle, Handle, Handle, i32) -> i32
        );
        let copy = bind!(
            "SDL_RenderCopy",
            unsafe extern "C" fn(Handle, Handle, Handle, Handle) -> i32
        );
        let show = bind!("SDL_RenderPresent", unsafe extern "C" fn(Handle));
        let poll = bind!("SDL_PollEvent", unsafe extern "C" fn(Handle) -> i32);
        let keyboard = bind!(
            "SDL_GetKeyboardState",
            unsafe extern "C" fn(*mut i32) -> *const u8
        );
        let audio = bind!(
            "SDL_OpenAudioDevice",
            unsafe extern "C" fn(*const c_char, i32, *const AudioSpec, *mut AudioSpec, i32) -> u32
        );
        let pause = bind!("SDL_PauseAudioDevice", unsafe extern "C" fn(u32, i32));
        let queue = bind!(
            "SDL_QueueAudio",
            unsafe extern "C" fn(u32, *const c_void, u32) -> i32
        );
        let queued = bind!("SDL_GetQueuedAudioSize", unsafe extern "C" fn(u32) -> u32);
        ensure!(init(0x20) == 0, "SDL video unavailable. Try --pyboy");
        struct Quit(unsafe extern "C" fn());
        impl Drop for Quit {
            fn drop(&mut self) {
                unsafe { (self.0)() }
            }
        }
        let _guard = Quit(quit);
        let w = create(
            c"RGB | Arrows  X/Z  Enter/Backspace  Esc to quit".as_ptr(),
            0x2fff0000,
            0x2fff0000,
            640,
            576,
            4,
        );
        ensure!(!w.is_null(), "could not create SDL window");
        let r = renderer(w, -1, 0);
        ensure!(!r.is_null(), "could not create SDL renderer");
        let t = texture(r, 0x17101803, 1, 160, 144);
        ensure!(!t.is_null(), "could not create RGB24 texture");
        let spec = AudioSpec {
            freq: rgb_emulator::AUDIO_HZ as i32,
            format: 0x8010,
            channels: 2,
            samples: 1024,
            silence: 0,
            padding: 0,
            size: 0,
            callback: None,
            userdata: null_mut(),
        };
        let device = if init(0x10) == 0 {
            audio(std::ptr::null(), 0, &spec, null_mut(), 0)
        } else {
            0
        };
        if device != 0 {
            pause(device, 0)
        } else {
            eprintln!("SDL audio unavailable. Playing silently.")
        }
        while !stop.load(Ordering::Relaxed) {
            // SDL_Event is a 56-byte union on both supported 64-bit hosts.
            let mut event = [0u64; 8];
            while poll(event.as_mut_ptr().cast()) != 0 {
                if event[0] as u32 == 0x100 {
                    return Ok(());
                }
            }
            let mut n = 0;
            let p = keyboard(&mut n);
            ensure!(n >= 83 && !p.is_null(), "missing SDL keyboard");
            let state = std::slice::from_raw_parts(p, n as usize);
            if state[41] != 0 {
                break;
            }
            scenario::tick(&mut machine, keys(state))?;
            frame += 1;
            let mut samples = [0i16; 4096];
            let count = machine.drain_audio(&mut samples);
            if device != 0 && queued(device) < 16384 {
                ensure!(
                    queue(device, samples.as_ptr().cast(), (count * 2) as u32) == 0,
                    "SDL audio queue failed"
                )
            }
            if let Some(pixels) = machine.pixels() {
                ensure!(
                    pixels.len() == 160 * 144 * 3
                        && update(t, null_mut(), pixels.as_ptr().cast_mut().cast(), 480) == 0
                        && copy(r, t, null_mut(), null_mut()) == 0,
                    "SDL frame update failed"
                );
                show(r);
                if frame % 6 == 0 {
                    let record = layout
                        .as_ref()
                        .map(|l| l.state(&machine, frame))
                        .transpose()?
                        .flatten();
                    scenario::png(&screen.0, pixels, record.as_ref())?;
                }
            }
            if battery {
                if let Some((id, bytes)) = machine.committed_save() {
                    if id != generation {
                        commit(&save, bytes.as_ref())?;
                        generation = id;
                    }
                }
            }
            next += Duration::from_secs_f64(rgb_emulator::FRAME_CYCLES as f64 / 4194304.0);
            std::thread::sleep(next.saturating_duration_since(Instant::now()));
            if next.elapsed() > Duration::from_millis(100) {
                next = Instant::now()
            }
        }
    }
    drop(screen);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn joypad() {
        let mut k = [0; 83];
        k[27] = 1;
        k[82] = 1;
        assert_eq!(keys(&k), 0x14)
    }
    #[test]
    fn battery() -> Result<()> {
        let d = tempfile::tempdir()?;
        let p = d.path().join("game.gb.ram");
        commit(&p, &[5; 8192])?;
        assert!(commit(&p, &[0; 32]).is_err());
        assert_eq!(read(&p, 8192)?, vec![5; 8192]);
        Ok(())
    }
}
