// SPDX-License-Identifier: MIT
use crate::{
    common::parse,
    rooms::{nonce, Rooms},
};
use anyhow::{ensure, Context, Result};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::Path,
    process::Command,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use subtle::ConstantTimeEq;
pub enum Page {
    Rooms,
    World,
    Player(Box<crate::studio::Player>),
}
impl Page {
    fn paths(&self) -> (&'static str, &'static str, &'static [u8], &'static [u8]) {
        match self {
            Self::Rooms => (
                "/rooms",
                "/editor.js",
                include_bytes!("../../editor.html"),
                include_bytes!("../../editor.js"),
            ),
            Self::World => (
                "/world",
                "/ui.js",
                include_bytes!("../../studio/world.html"),
                include_bytes!("../../studio/world.js"),
            ),
            Self::Player(_) => (
                "/frame",
                "/ui.js",
                include_bytes!("../../studio/play.html"),
                include_bytes!("../../studio/play.js"),
            ),
        }
    }
}
struct Session {
    host: String,
    token: String,
    page: Mutex<Page>,
}
struct Reply(u16, &'static str, Vec<u8>);
fn json(status: u16, value: impl Into<serde_json::Value>) -> Reply {
    Reply(
        status,
        "application/json",
        value.into().to_string().into_bytes(),
    )
}

impl Session {
    fn handle(&self, stream: &mut TcpStream) -> Result<Reply> {
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut buf = [0; 16384];
        let mut used = 0;
        let mut headers = [httparse::EMPTY_HEADER; 48];
        let len = loop {
            stream.set_read_timeout(Some(
                deadline
                    .checked_duration_since(Instant::now())
                    .context("timeout")?,
            ))?;
            let n = stream.read(&mut buf[used..])?;
            ensure!(n > 0, "invalid request");
            used += n;
            if let Some(pos) = buf[..used].windows(4).position(|s| s == b"\r\n\r\n") {
                break pos + 4;
            }
        };
        let mut req = httparse::Request::new(&mut headers);
        ensure!(
            req.parse(&buf[..len])? == httparse::Status::Complete(len),
            "bad HTTP request"
        );
        let header = |key: &str| -> Result<&str> {
            let mut values = req
                .headers
                .iter()
                .filter(|h| h.name.eq_ignore_ascii_case(key));
            let value = values.next().map_or(&b""[..], |h| h.value);
            ensure!(values.next().is_none(), "duplicate header");
            Ok(std::str::from_utf8(value)?)
        };
        if header("Host")? != self.host {
            return Ok(json(403, "Invalid host"));
        }
        ensure!(
            !req.headers
                .iter()
                .any(|h| h.name.eq_ignore_ascii_case("Transfer-Encoding")),
            "transfer encoding unsupported"
        );
        let (endpoint, script, html, js) = self
            .page
            .lock()
            .map_err(|_| anyhow::anyhow!("Session unavailable"))?
            .paths();
        match (req.method, req.path) {
            (Some("GET"), Some("/")) => return Ok(Reply(200, "text/html", html.to_vec())),
            (Some("GET"), Some(path)) if path == script => {
                return Ok(Reply(200, "text/javascript", js.to_vec()))
            }
            (Some("GET"), Some("/theme.css")) if endpoint != "/rooms" => {
                return Ok(Reply(
                    200,
                    "text/css",
                    include_bytes!("../../studio/theme.css").to_vec(),
                ))
            }
            (Some("GET" | "POST"), Some(path)) if path == endpoint => {}
            _ => return Ok(json(403, "Invalid editor session")),
        }
        let post = req.method == Some("POST");
        if !bool::from(header("X-RGB")?.as_bytes().ct_eq(self.token.as_bytes()))
            || (post && header("Origin")? != format!("http://{}", self.host))
        {
            return Ok(json(403, "Invalid editor session"));
        }
        let body = if post {
            let size: usize = header("Content-Length")?.parse()?;
            ensure!(
                (1..=if endpoint == "/world" { 131072 } else { 65536 }).contains(&size)
                    && header("Content-Type")?.split(';').next() == Some("application/json"),
                "expected small JSON document"
            );
            let mut body = buf[len..used].to_vec();
            ensure!(body.len() <= size, "bad length");
            while body.len() < size {
                stream.set_read_timeout(Some(
                    deadline
                        .checked_duration_since(Instant::now())
                        .context("timeout")?,
                ))?;
                let mut chunk = [0; 8192];
                let n = stream.read(&mut chunk[..8192.min(size - body.len())])?;
                ensure!(n > 0, "short body");
                body.extend(&chunk[..n]);
            }
            Some(parse(&body)?)
        } else {
            None
        };
        let mut page = self
            .page
            .lock()
            .map_err(|_| anyhow::anyhow!("Session unavailable"))?;
        let result = match &mut *page {
            Page::World => crate::studio::world(body)?,
            Page::Player(player) => player.send(body)?,
            Page::Rooms => {
                let rooms = Rooms::open(Path::new("assets"))?;
                if let Some(edit) = body {
                    rooms.save(&edit)?
                } else {
                    Some(rooms.snapshot()?)
                }
            }
        };
        Ok(match result {
            Some(v) => json(200, v),
            None => json(
                409,
                "File changed or already exists. Reload the editor or choose a new recording name.",
            ),
        })
    }
    fn respond(&self, mut conn: TcpStream) -> Result<()> {
        let Reply(status, mime, data) = self
            .handle(&mut conn)
            .unwrap_or_else(|e| json(400, e.to_string()));
        conn.set_write_timeout(Some(Duration::from_secs(5)))?;
        write!(conn,"HTTP/1.1 {status} {}\r\nConnection: close\r\nContent-Type: {mime}; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src data:; connect-src 'self'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'\r\n\r\n",if status==200{"OK"}else{"Error"},data.len())?;
        conn.write_all(&data)?;
        // Reject invalid headers before parsing their body. Closing with unread
        // bytes can reset the connection and discard the error on macOS.
        conn.shutdown(std::net::Shutdown::Write)?;
        if status != 200 {
            conn.set_read_timeout(Some(Duration::from_millis(100)))?;
            let mut unread = [0; 8192];
            let _ = conn.read(&mut unread);
        }
        Ok(())
    }
}
pub fn serve(no_open: bool) -> Result<()> {
    crate::project::version()?;
    if crate::common::exists(Path::new("assets/studio.json"))? {
        crate::studio::world(None)?;
        return start(no_open, Page::World);
    }
    Rooms::open("assets".as_ref())?.snapshot()?;
    start(no_open, Page::Rooms)
}
pub fn start(no_open: bool, page: Page) -> Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let session = Arc::new(Session {
        host: listener.local_addr()?.to_string(),
        token: nonce()?,
        page: Mutex::new(page),
    });
    let url = format!("http://{}/#{}", session.host, session.token);
    println!("{url}\nPress Ctrl-C to close this session.");
    std::io::stdout().flush()?;
    if !no_open {
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        if let Err(e) = crate::common::run(Command::new(opener).arg(url)) {
            eprintln!("Open the printed URL in your browser ({e})")
        }
    }
    for conn in listener.incoming() {
        let conn = conn?;
        if Arc::strong_count(&session) > 8 {
            continue;
        }
        let s = session.clone();
        std::thread::spawn(move || {
            let _ = s.respond(conn);
        });
    }
    Ok(())
}
