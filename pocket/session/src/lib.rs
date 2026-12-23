//! One serialized owner of the emulated machine. Images and evidence are encoded by readers.
#![forbid(unsafe_code)]
mod history;
mod inspection;
pub mod local;
pub mod replay;
pub mod save;
mod snapshot;
pub mod tools;
mod worker;
pub use rgb_emulator::{AUDIO_HZ, AUDIO_QUEUE_FRAMES, MAX_ROM_BYTES, SAVE_RAM_BYTES};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
pub use snapshot::*;
use std::sync::Arc;
pub use worker::*;

pub const CLOCK: u64 = 4_194_304;
pub const STEP_BUDGET: u64 = rgb_emulator::FRAME_CYCLES * 360;
pub const PIN_LIMIT: usize = 8;
pub const PAGE_LIMIT: usize = 128;
pub const REVISION: &str = env!("POCKET_REVISION");

pub fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Profile {
    pub version: u8,
    pub rom_sha256: String,
    pub descriptor_sha256: Option<String>,
    pub engine_revision: String,
    pub system: String,
    pub startup_profile: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_save_sha256: Option<String>,
}
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Identity {
    #[serde(flatten)]
    pub profile: Profile,
    pub session_id: String,
    pub run_id: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub boundary: u64,
    pub cycle: u64,
    pub buttons: u8,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Status {
    #[serde(flatten)]
    pub identity: Arc<Identity>,
    pub running: bool,
    pub display_enabled: bool,
    pub frame: u64,
    pub cycle: u64,
    pub pc: u16,
    pub buttons: u8,
    pub queued: u8,
    pub earliest: Option<u64>,
    pub fault: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    InvalidRom(rgb_emulator::LoadError),
    InvalidSave(rgb_emulator::SaveRamError),
    InvalidRange,
    Unavailable(Region),
    NotReady,
    UnknownRom,
    UnknownObject,
    FrameEvicted {
        earliest: u64,
        latest: u64,
    },
    CaptureExpired,
    PinLimit,
    StaleRun,
    WrongSession,
    DuplicateRequest,
    RequestLimit,
    InvalidTransition,
    Forbidden,
    Closed,
    Interrupted {
        reason: rgb_emulator::StopReason,
        elapsed: u64,
        status: Box<Status>,
    },
}
pub type Result<T> = std::result::Result<T, Error>;
