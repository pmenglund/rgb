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
struct Session {
    host: String,
    token: String,
    lock: Mutex<()>,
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
        match (req.method, req.path) {
            (Some("GET"), Some("/")) => {
                return Ok(Reply(
                    200,
                    "text/html",
                    include_bytes!("../../editor.html").to_vec(),
                ))
            }
            (Some("GET"), Some("/editor.js")) => {
                return Ok(Reply(
                    200,
                    "text/javascript",
                    include_bytes!("../../editor.js").to_vec(),
                ))
            }
            (Some("GET" | "POST"), Some("/rooms")) => {}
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
                (1..=65536).contains(&size)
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
        let _lock = self
            .lock
            .lock()
            .map_err(|_| anyhow::anyhow!("editor unavailable"))?;
        let rooms = Rooms::open(Path::new("assets"))?;
        if let Some(edit) = body {
            return Ok(match rooms.save(&edit)? {
                Some(v) => json(200, v),
                None => json(409, "File changed on disk. Reload before editing again."),
            });
        }
        Ok(json(200, rooms.snapshot()?))
    }
    fn respond(&self, mut conn: TcpStream) -> Result<()> {
        let Reply(status, mime, data) = self
            .handle(&mut conn)
            .unwrap_or_else(|e| json(400, e.to_string()));
        conn.set_write_timeout(Some(Duration::from_secs(5)))?;
        write!(conn,"HTTP/1.1 {status} {}\r\nConnection: close\r\nContent-Type: {mime}; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'; script-src 'self'; style-src 'unsafe-inline'; img-src data:; connect-src 'self'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'\r\n\r\n",if status==200{"OK"}else{"Error"},data.len())?;
        conn.write_all(&data)?;
        Ok(())
    }
}
pub fn serve(no_open: bool) -> Result<()> {
    crate::project::version()?;
    Rooms::open("assets".as_ref())?.snapshot()?;
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let session = Arc::new(Session {
        host: listener.local_addr()?.to_string(),
        token: nonce()?,
        lock: Mutex::new(()),
    });
    let url = format!("http://{}/#{}", session.host, session.token);
    println!("{url}\nRun rgb dev in another terminal for live preview. Ctrl-C closes the editor.");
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
