//! Bounded, newline-delimited MCP over stdio with rmcp tool descriptions and results.
#![forbid(unsafe_code)]
use rgb_pocket_session::{
    Session,
    local::{LocalServer, REQUEST_LIMIT, Remote, read_regular as bytes, receive},
    tools::{Call, Cartridge, Endpoint, Library, Outcome, SPECS},
};
use rmcp::model::{CallToolResult, ContentBlock, Tool};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    env,
    fs::File,
    io::{self, BufRead, Read, Write},
    net::Shutdown,
    path::{Path, PathBuf},
    process::ExitCode,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    project: String,
    #[serde(default)]
    control: bool,
    #[serde(default = "history")]
    history_seconds: u32,
    #[serde(default)]
    roms: Vec<Rom>,
    #[serde(default)]
    start: Option<String>,
}
fn history() -> u32 {
    10
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rom {
    id: String,
    rom: PathBuf,
    descriptor: Option<PathBuf>,
}

fn invalid() -> io::Error {
    io::ErrorKind::InvalidInput.into()
}
fn library(path: &Path) -> io::Result<(Config, Library)> {
    let config: Config = serde_json::from_slice(&bytes(path, 65536)?).map_err(|_| invalid())?;
    let base = path.parent().ok_or_else(invalid)?;
    let mut games = Library::new();
    if config.project.is_empty()
        || config.roms.is_empty()
        || config.roms.len() > 32
        || config.history_seconds > rgb_pocket_session::MAX_HISTORY_SECONDS
    {
        return Err(invalid());
    }
    for game in &config.roms {
        if game.id.is_empty()
            || game.id.len() > 64
            || !game
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            || games.contains_key(&game.id)
        {
            return Err(invalid());
        }
        games.insert(
            game.id.clone(),
            Cartridge {
                bytes: bytes(&base.join(&game.rom), rgb_pocket_session::MAX_ROM_BYTES)?,
                descriptor: game
                    .descriptor
                    .as_ref()
                    .map(|p| bytes(&base.join(p), 65536))
                    .transpose()?,
            },
        );
    }
    Ok((config, games))
}

enum Target {
    Owned(Endpoint),
    Attached(Remote),
}
impl Target {
    fn call(&mut self, call: Call) -> Outcome {
        match self {
            Self::Owned(e) => e.call(call),
            Self::Attached(r) => r
                .call(call)
                .unwrap_or_else(|_| Outcome::failure("attachment", "closed")),
        }
    }
}

fn load(path: &Path) -> io::Result<Target> {
    let (config, mut games) = library(path)?;
    let endpoint = if let Some(id) = config.start {
        let cart = games.remove(&id).ok_or_else(invalid)?;
        let session = Session::open(cart.bytes, cart.descriptor, config.history_seconds)
            .map_err(|_| invalid())?;
        let client = session.connect(config.control).map_err(|_| invalid())?;
        Endpoint::attached(session.id, client, config.control)
    } else {
        if !config.control {
            return Err(invalid());
        }
        let mut id = [0u8; 16];
        File::open("/dev/urandom")?.read_exact(&mut id)?;
        Endpoint::idle(
            format!("session-{}", rgb_pocket_session::digest(&id)),
            games,
            config.history_seconds,
            true,
        )
    };
    Ok(Target::Owned(endpoint))
}

// This local host exercises the same explicit owner operations as the app.
// Owner commands are on its private stdin and are never MCP tools.
fn host(config: &Path, dir: &Path) -> io::Result<()> {
    let (settings, mut games) = library(config)?;
    let cart = games
        .remove(&settings.start.ok_or_else(invalid)?)
        .ok_or_else(invalid)?;
    let session = Session::open(cart.bytes, cart.descriptor, settings.history_seconds)
        .map_err(|_| invalid())?;
    let server = LocalServer::bind(dir, session.clone())?;
    let observer = session.connect(false).map_err(|_| invalid())?;
    let mut owner = Some(session.connect(true).map_err(|_| invalid())?);
    println!("ready");
    let mut input = io::stdin().lock();
    while let Ok(command) = receive::<String>(&mut input, 128) {
        match command.as_str() {
            "grant" => {
                if let Some(local) = owner.take() {
                    local.revoke().map_err(|_| invalid())?;
                }
                server.grant()?;
            }
            "reclaim" => {
                server.reclaim();
                if owner.is_none() {
                    owner = Some(session.connect(true).map_err(|_| invalid())?);
                }
            }
            "reset" => {
                let c = owner.as_ref().ok_or_else(invalid)?;
                let s = c.status().map_err(|_| invalid())?;
                c.reset(rgb_pocket_session::Request::new(&s.identity, "owner-reset"))
                    .map_err(|_| invalid())?;
            }
            "status" => {}
            "quit" => break,
            _ => return Err(invalid()),
        }
        println!(
            "{}",
            json!({"status":observer.status().map_err(|_|invalid())?,"grant":server.has_controller()})
        );
    }
    Ok(())
}

fn tool_list() -> Value {
    let tools = SPECS
        .iter()
        .map(|s| {
            Tool::new(
                s.name,
                s.description,
                s.schema().as_object().unwrap().clone(),
            )
        })
        .collect::<Vec<_>>();
    json!({"tools":tools})
}
fn tool_result(out: Outcome) -> Value {
    let mut result = if out.error {
        CallToolResult::structured_error(out.data)
    } else {
        CallToolResult::structured(out.data)
    };
    result.result_type = None;
    if let Some(image) = out.png {
        result.content.push(ContentBlock::image(image, "image/png"));
    }
    json!(result)
}
fn rpc_error(id: &Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}

#[derive(PartialEq)]
enum Phase {
    New,
    Handshake,
    Ready,
}
fn respond(target: &mut Target, phase: &mut Phase, request: Value) -> Option<Value> {
    let id = &request["id"];
    if request["jsonrpc"] != "2.0"
        || !request["method"].is_string()
        || (!id.is_null() && !id.is_string() && !id.is_i64())
    {
        return Some(rpc_error(&Value::Null, -32600, "Invalid Request"));
    }
    let method = request["method"].as_str()?;
    if id.is_null() {
        if method == "notifications/initialized" && *phase == Phase::Handshake {
            *phase = Phase::Ready;
        }
        return None;
    }
    let result = match method {
        "initialize" if *phase == Phase::New => {
            let Some(version) = request["params"]["protocolVersion"].as_str() else {
                return Some(rpc_error(id, -32602, "Missing protocolVersion"));
            };
            let version = match version {
                "2025-06-18" | "2025-03-26" | "2024-11-05" => version,
                _ => "2025-11-25",
            };
            *phase = Phase::Handshake;
            json!({"protocolVersion":version,"capabilities":{"tools":{"listChanged":false}},
                "serverInfo":{"name":"rgb-pocket","version":env!("CARGO_PKG_VERSION")}})
        }
        "ping" => json!({}),
        _ if *phase != Phase::Ready => return Some(rpc_error(id, -32002, "Initialize first")),
        "tools/list" => tool_list(),
        "tools/call" => {
            let mut params = request["params"].clone();
            if let Some(obj) = params.as_object_mut() {
                obj.remove("_meta");
            }
            let Ok(call) = serde_json::from_value::<Call>(params) else {
                return Some(rpc_error(id, -32602, "Invalid tool arguments"));
            };
            tool_result(target.call(call))
        }
        _ => return Some(rpc_error(id, -32601, "Method not found")),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}
fn serve(mut target: Target) -> io::Result<()> {
    let shutdown = match &target {
        Target::Attached(r) => Some(r.shutdown_handle()?),
        _ => None,
    };
    let (tx, rx) = mpsc::sync_channel(16);
    let closed = Arc::new(AtomicBool::new(false));
    let stop = closed.clone();
    std::thread::spawn(move || {
        let mut stdin = io::stdin().lock();
        loop {
            let mut line = Vec::new();
            match stdin
                .by_ref()
                .take(REQUEST_LIMIT as u64 + 1)
                .read_until(b'\n', &mut line)
            {
                Ok(0) | Err(_) => break,
                Ok(n) if n > REQUEST_LIMIT || line.last() != Some(&b'\n') => break,
                _ => {
                    if tx.try_send(line).is_err() {
                        break;
                    }
                }
            }
        }
        stop.store(true, Ordering::Release);
        if let Some(socket) = shutdown {
            let _ = socket.shutdown(Shutdown::Both);
        }
    });
    // A peer may close stdin without draining its output pipe. Keep the
    // machine owner independent of a blocked write and bound pending replies.
    let (replies, output) = mpsc::sync_channel::<Value>(4);
    std::thread::spawn(move || {
        let mut out = io::stdout().lock();
        for response in output {
            if writeln!(out, "{response}")
                .and_then(|_| out.flush())
                .is_err()
            {
                // The transport has gone away. Closing the process also closes
                // its socket even if the stdin reader is still blocked.
                drop(out);
                std::process::exit(0);
            }
        }
    });
    let mut phase = Phase::New;
    for line in rx {
        if closed.load(Ordering::Acquire) {
            break;
        }
        let response = match serde_json::from_slice(&line) {
            Ok(request) => respond(&mut target, &mut phase, request),
            Err(_) => Some(rpc_error(&Value::Null, -32700, "Parse error")),
        };
        if let Some(response) = response
            && replies.try_send(response).is_err()
        {
            break;
        }
    }
    Ok(())
}

fn run() -> io::Result<()> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    match args.as_slice() {
        [mode, path] if mode == "--headless" => serve(load(Path::new(path))?),
        [mode, path] if mode == "--observe" || mode == "--control" => serve(Target::Attached(
            Remote::connect(Path::new(path), mode == "--control")?,
        )),
        [mode, path, dir] if mode == "--local-host" => host(Path::new(path), Path::new(dir)),
        _ => Err(invalid()),
    }
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!(
                "Pocket MCP failed ({:?}). Check the trusted launch configuration and session grant.",
                e.kind()
            );
            ExitCode::FAILURE
        }
    }
}
