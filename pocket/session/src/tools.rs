//! Transport-independent commands. A trusted launcher provides cartridge bytes and access.
use crate::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Call {
    pub name: String,
    #[serde(default)]
    pub arguments: serde_json::Map<String, Value>,
}

#[derive(Serialize, Deserialize)]
pub struct Outcome {
    pub data: Value,
    pub error: bool,
    pub png: Option<String>,
}

impl Outcome {
    pub fn failure(op: &str, reason: &str) -> Self {
        Self {
            data: json!({"operation":op,"reason":reason}),
            error: true,
            png: None,
        }
    }
    fn ok(data: Value) -> Self {
        Self {
            data,
            error: false,
            png: None,
        }
    }
    fn image(data: Value, s: &Snapshot) -> Result<Self> {
        Ok(Self {
            data,
            error: false,
            png: Some(STANDARD.encode(s.png().map_err(|_| Error::Closed)?)),
        })
    }
}

pub struct Cartridge {
    pub bytes: Vec<u8>,
    pub descriptor: Option<Vec<u8>>,
}
pub type Library = BTreeMap<String, Cartridge>;

// A private replay needs the exact initial identity. An invited observer or
// controller must not receive a fingerprint of the player's battery bytes.
// Only inspect protocol envelopes, never game-defined object names.
fn redact_battery(value: &mut Value) {
    let Some(map) = value.as_object_mut() else {
        return;
    };
    if map.remove("initial_save_sha256").is_some()
        && let Some(machine) = map.get_mut("machine").and_then(Value::as_object_mut)
        && machine.get("ram_bank").is_some_and(Value::is_number)
    {
        machine.remove("memory_sha256");
    }
    if let Some(profile) = map.get_mut("profile").and_then(Value::as_object_mut)
        && profile.remove("initial_save_sha256").is_some()
    {
        map.remove("initial_state_sha256");
    }
    if let Some(status) = map.get_mut("status") {
        redact_battery(status);
    }
    if let Some(sessions) = map.get_mut("sessions").and_then(Value::as_array_mut) {
        for session in sessions {
            redact_battery(session);
        }
    }
}

pub struct Endpoint {
    attached: bool,
    session: String,
    active: Option<Client>,
    control: bool,
    library: Library,
    seconds: u32,
    start: Option<(String, String, Value)>,
}

pub struct Spec {
    pub name: &'static str,
    pub description: &'static str,
    pub required: &'static [&'static str],
    pub optional: &'static [&'static str],
    pub control: bool,
}

macro_rules! spec{
    ($name:literal,$description:literal,[$($req:literal),*],[$($opt:literal),*],$control:literal)=>{
        Spec{name:$name,description:$description,required:&[$($req),*],optional:&[$($opt),*],control:$control}
    };
}

pub const SPECS: &[Spec] = &[
    spec!(
        "sessions",
        "List the selected session, available cartridges, display and permissions.",
        [],
        [],
        false
    ),
    spec!(
        "history",
        "Page completed frames in order. Use absolute frame numbers and optional object.field names.",
        ["session", "run"],
        ["first", "last", "limit", "fields"],
        false
    ),
    spec!(
        "capture",
        "Pin an exact retained picture or the latest completed picture.",
        ["session", "run"],
        ["frame", "image"],
        false
    ),
    spec!(
        "screen",
        "Read the pinned, unscaled RGB screen as a PNG.",
        ["capture_id"],
        [],
        false
    ),
    spec!(
        "read_memory",
        "Read 1 to 4096 mapped bytes from a pinned observation.",
        ["capture_id", "address", "length"],
        [],
        false
    ),
    spec!(
        "list_objects",
        "List published object names and field types or the reason they are unavailable.",
        ["capture_id"],
        [],
        false
    ),
    spec!(
        "get_object",
        "Read one named game object from a capture.",
        ["capture_id", "object"],
        [],
        false
    ),
    spec!(
        "release_capture",
        "Release a pin held by this connection.",
        ["capture_id"],
        [],
        false
    ),
    spec!(
        "replay_log",
        "Read applied input changes from an inclusive T-cycle.",
        ["session", "run"],
        ["from_cycle", "limit"],
        false
    ),
    spec!(
        "start",
        "Start an allowed cartridge in an idle session. Set run to idle.",
        ["session", "run", "request_id", "rom"],
        [],
        true
    ),
    spec!(
        "set_buttons",
        "Replace held mask for the next interval. Bits 0–7 are Right, Left, Up, Down, A, B, Select, Start.",
        ["session", "run", "request_id", "buttons"],
        [],
        true
    ),
    spec!(
        "pause",
        "Pause a running session at the next boundary.",
        ["session", "run", "request_id"],
        [],
        true
    ),
    spec!(
        "resume",
        "Resume normal paced execution.",
        ["session", "run", "request_id"],
        [],
        true
    ),
    spec!(
        "step_frame",
        "Advance one picture while paused and pin it. Retry with the same request ID.",
        ["session", "run", "request_id"],
        ["image", "budget"],
        true
    ),
];

impl Spec {
    pub fn schema(&self) -> Value {
        let mut properties = json!({});
        for &key in self.required.iter().chain(self.optional) {
            properties[key] = match key {
                "image" => json!({"type":"boolean"}),
                "fields" => {
                    json!({"type":"array","items":{"type":"string","maxLength":128},"maxItems":32})
                }
                "address" | "length" | "buttons" | "first" | "last" | "limit" | "frame"
                | "budget" | "from_cycle" => {
                    let (min, max) = limits(key);
                    json!({"type":"integer","minimum":min,"maximum":max})
                }
                _ => json!({"type":"string","minLength":1,"maxLength":128}),
            };
        }
        json!({"type":"object","properties":properties,"required":self.required,"additionalProperties":false})
    }
    fn validate(&self, call: &Call) -> bool {
        let args = &call.arguments;
        self.required.iter().all(|k| args.contains_key(*k))
            && args.iter().all(|(k, v)| {
                let key = k.as_str();
                (self.required.contains(&key) || self.optional.contains(&key))
                    && match key {
                        "image" => v.is_boolean(),
                        "fields" => v.as_array().is_some_and(|a| {
                            a.len() <= 32
                                && a.iter().all(|f| {
                                    f.as_str().is_some_and(|s| {
                                        s.len() <= 128 && s.split_once('.').is_some()
                                    })
                                })
                        }),
                        "address" | "length" | "buttons" | "first" | "last" | "limit" | "frame"
                        | "budget" | "from_cycle" => {
                            let (min, max) = limits(key);
                            v.as_u64().is_some_and(|n| (min..=max).contains(&n))
                        }
                        _ => v.as_str().is_some_and(|s| !s.is_empty() && s.len() <= 128),
                    }
            })
    }
}
fn limits(k: &str) -> (u64, u64) {
    match k {
        "address" => (0, 65535),
        "length" => (1, 4096),
        "limit" => (1, PAGE_LIMIT as u64),
        "buttons" => (0, 255),
        "budget" => (4, STEP_BUDGET),
        "from_cycle" => (0, u64::MAX),
        _ => (1, u64::MAX),
    }
}

impl Endpoint {
    pub fn idle(session: String, library: Library, seconds: u32, control: bool) -> Self {
        Self {
            session,
            attached: false,
            active: None,
            control,
            library,
            seconds,
            start: None,
        }
    }
    pub fn attached(session: String, client: Client, control: bool) -> Self {
        Self {
            session,
            attached: true,
            active: Some(client),
            control,
            library: Library::new(),
            seconds: 0,
            start: None,
        }
    }
    pub fn client(&self) -> Option<Client> {
        self.active.clone()
    }

    pub fn call(&mut self, call: Call) -> Outcome {
        let mut response = self.handle(call);
        if self.attached {
            redact_battery(&mut response.data);
        }
        response
    }

    fn handle(&mut self, call: Call) -> Outcome {
        let Some(spec) = SPECS.iter().find(|s| s.name == call.name) else {
            return Outcome::failure("unknown", "unknown_tool");
        };
        if spec.control && !self.control {
            return Outcome::failure(spec.name, "forbidden");
        }
        // Keep validation precedence without disclosing the active run to
        // a request that omitted or misidentified its required session.
        let session_matches = match call.arguments.get("session") {
            Some(id) => id == &self.session,
            None => !spec.required.contains(&"session"),
        };
        if !spec.validate(&call) {
            return if session_matches {
                self.failure(spec.name, "invalid_arguments")
            } else {
                Outcome::failure(spec.name, "invalid_arguments")
            };
        }
        if !session_matches {
            return Outcome::failure(spec.name, "wrong_session");
        }
        match self.dispatch(call) {
            Ok(result) => result,
            Err(e) => {
                // Interrupted commands already carry their exact stopping point.
                let mut result = match e {
                    Error::Forbidden | Error::WrongSession | Error::Interrupted { .. } => {
                        Outcome::failure(spec.name, e.reason())
                    }
                    _ => self.failure(spec.name, e.reason()),
                };
                match e {
                    Error::FrameEvicted { earliest, latest } => {
                        result.data["earliest"] = json!(earliest);
                        result.data["latest"] = json!(latest);
                    }
                    Error::Interrupted {
                        status, elapsed, ..
                    } => {
                        result.data["status"] = json!(status);
                        result.data["elapsed_cycles"] = json!(elapsed);
                    }
                    Error::Unavailable(range) => result.data["region"] = json!(range),
                    _ => {}
                }
                result
            }
        }
    }

    fn failure(&self, op: &str, reason: &str) -> Outcome {
        let mut result = Outcome::failure(op, reason);
        if let Some(client) = &self.active
            && let Ok(status) = client.status()
        {
            result.data["status"] = json!(status);
        }
        result
    }

    fn dispatch(&mut self, call: Call) -> Result<Outcome> {
        let a = call.arguments;
        let op = call.name.as_str();
        let string = |k: &str| a[k].as_str().unwrap();
        let number = |k: &str, default| a.get(k).and_then(Value::as_u64).unwrap_or(default);
        let limit = number("limit", 32) as usize;
        if op == "sessions" {
            let status = self.active.as_ref().map(Client::status).transpose()?;
            return Ok(Outcome::ok(
                json!({"sessions":[{"session_id":self.session,"control":self.control,
                "roms":self.library.keys().collect::<Vec<_>>(),"status":status}]}),
            ));
        }
        if op == "start" {
            if string("run") != "idle" {
                return Err(Error::StaleRun);
            }
            let key = string("request_id");
            let role = string("rom");
            if let Some((request, rom, status)) = &self.start
                && key == request
                && role == rom
            {
                return Ok(Outcome::ok(status.clone()));
            }
            if self.active.is_some() {
                return Err(Error::InvalidTransition);
            }
            let cart = self.library.get(role).ok_or(Error::UnknownRom)?;
            let session = Session::open_with_id(
                cart.bytes.clone(),
                cart.descriptor.clone(),
                self.seconds,
                self.session.clone(),
            )?;
            let client = session.connect(self.control)?;
            let status = json!(client.status()?);
            self.start = Some((key.into(), role.into(), status.clone()));
            self.active = Some(client);
            return Ok(Outcome::ok(status));
        }
        let c = self.active.as_ref().ok_or(Error::NotReady)?;
        let req = || Request {
            session: self.session.clone(),
            run: string("run").into(),
            id: string("request_id").into(),
        };
        let pin = || c.pinned(string("capture_id"));
        let response = match op {
            "history" => {
                let h = c.history(
                    string("run"),
                    number("first", 1),
                    number("last", u64::MAX),
                    limit,
                )?;
                let mut frames = Vec::new();
                for frame in h.frames {
                    let mut values = json!({});
                    if let Some(fields) = a.get("fields").and_then(Value::as_array)
                        && let Game::Available { objects, .. } = &frame.game
                    {
                        for f in fields {
                            let key = f.as_str().unwrap();
                            let (object, field) = key.split_once('.').unwrap();
                            values[key] = json!(objects.get(object).and_then(|o| o.get(field)));
                        }
                    }
                    frames.push(
                        json!({"frame":frame.frame,"cycle":frame.cycle,"buttons":frame.buttons,
                        "available":matches!(frame.game,Game::Available{..}),"fields":values}),
                    );
                }
                json!({"earliest":h.earliest,"latest":h.latest,"frames":frames,"lost":number("first",h.earliest)<h.earliest})
            }
            "replay_log" => json!(c.inputs(string("run"), number("from_cycle", 0), limit)?),
            "capture" | "step_frame" => {
                let cap = if op == "capture" {
                    c.capture(string("run"), a.get("frame").and_then(Value::as_u64))?
                } else {
                    c.step_with(req(), number("budget", STEP_BUDGET), Arc::default())?
                };
                let mut record = cap.digest_observation();
                record["screen"].as_object_mut().unwrap().remove("png");
                if a.get("image") == Some(&Value::Bool(true)) {
                    return Outcome::image(record, &cap.snapshot);
                }
                record
            }
            "screen" => {
                let s = pin()?;
                return Outcome::image(json!({"frame":s.frame,"rgb_sha256":s.rgb_sha256}), &s);
            }
            "read_memory" => {
                let s = pin()?;
                let address = number("address", 0) as u16;
                let length = number("length", 0) as usize;
                if s.identity.profile.initial_save_sha256.is_some()
                    && address <= 0xbfff
                    && usize::from(address).saturating_add(length) > 0xa000
                {
                    return Err(Error::Forbidden);
                }
                let bytes = s.read(address, length)?;
                json!({"address":address,"rom_bank":s.cpu.rom_bank,"frame":s.frame,"bytes":bytes})
            }
            "list_objects" | "get_object" => {
                let s = pin()?;
                match &s.game {
                    Game::Unavailable { reason, .. } => return Ok(self.failure(op, reason)),
                    Game::Available { objects, .. } if op == "get_object" => {
                        let object = string("object");
                        let fields = objects.get(object).ok_or(Error::UnknownObject)?;
                        json!({"object":object,"fields":fields,"frame":s.frame})
                    }
                    Game::Available { .. } => json!(s.game),
                }
            }
            "release_capture" => {
                c.release(string("capture_id"))?;
                json!({"released":true})
            }
            "set_buttons" => {
                let s = c.set_buttons(req(), number("buttons", 0) as u8)?;
                json!({"effective_frame":s.frame+1,"effective_cycle":s.cycle,"status":s})
            }
            "pause" => json!(c.pause(req())?),
            "resume" => json!(c.resume(req())?),
            _ => return Err(Error::InvalidRange),
        };
        Ok(Outcome::ok(response))
    }
}

impl Error {
    pub fn reason(&self) -> &'static str {
        use rgb_emulator::StopReason;
        match self {
            Error::NotReady => "not_ready",
            Error::CaptureExpired => "capture_expired",
            Error::FrameEvicted { .. } => "frame_evicted",
            Error::InvalidRange => "invalid_range",
            Error::PinLimit => "pin_limit",
            Error::RequestLimit => "request_limit",
            Error::StaleRun => "stale_run",
            Error::WrongSession => "wrong_session",
            Error::DuplicateRequest => "duplicate_request",
            Error::InvalidTransition => "invalid_transition",
            Error::Forbidden => "forbidden",
            Error::Closed => "closed",
            Error::InvalidRom(_) | Error::InvalidSave(_) => "invalid_rom",
            Error::UnknownRom => "unknown_rom",
            Error::Unavailable(_) => "memory_unavailable",
            Error::UnknownObject => "unknown_object",
            Error::Interrupted { reason, .. } => match reason {
                StopReason::Cancelled => "cancelled",
                StopReason::NoCompletedFrame => "no_completed_frame",
                StopReason::Stopped => "stopped",
                StopReason::Fault(_) => "faulted",
            },
        }
    }
}
