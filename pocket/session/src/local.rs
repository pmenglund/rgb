//! Owner-only session directory. Each control invitation is single use.
//! Local processes running as the same OS account are inside the trust boundary.
use crate::{
    Client, Session,
    tools::{Call, Endpoint, Outcome},
};
use rustix::process::geteuid;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    fs::{self, DirBuilder, OpenOptions},
    io::{self, BufRead, BufReader, Read, Write},
    net::Shutdown,
    os::unix::{
        fs::{DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt},
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};
use subtle::ConstantTimeEq;

pub const REQUEST_LIMIT: usize = 16 * 1024;
const RESPONSE_LIMIT: usize = 2 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(5);

fn denied() -> io::Error {
    io::ErrorKind::PermissionDenied.into()
}
fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

/// Open once, then inspect the same handle that supplies the bytes.
pub fn read_regular(path: &Path, limit: usize) -> io::Result<Vec<u8>> {
    use rustix::fs::OFlags;
    let file = OpenOptions::new()
        .read(true)
        .custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32)
        .open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() || meta.len() > limit as u64 {
        return Err(invalid());
    }
    let mut bytes = vec![];
    file.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(invalid());
    }
    Ok(bytes)
}

pub fn receive<T: DeserializeOwned>(reader: &mut impl BufRead, limit: usize) -> io::Result<T> {
    let mut bytes = Vec::new();
    reader
        .take(limit as u64 + 1)
        .read_until(b'\n', &mut bytes)?;
    if bytes.is_empty() {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    if bytes.len() > limit || bytes.last() != Some(&b'\n') {
        return Err(invalid());
    }
    serde_json::from_slice(&bytes).map_err(|_| invalid())
}
fn send(stream: &mut impl Write, value: &impl Serialize) -> io::Result<()> {
    let mut bytes = serde_json::to_vec(value).map_err(|_| invalid())?;
    if bytes.len() >= RESPONSE_LIMIT {
        return Err(invalid());
    }
    bytes.push(b'\n');
    stream.write_all(&bytes)?;
    stream.flush()
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Invitation {
    session: String,
    secret: String,
}
fn secret() -> io::Result<String> {
    let mut data = [0; 32];
    getrandom::fill(&mut data).map_err(|_| io::Error::other("random source unavailable"))?;
    Ok(crate::digest(&data))
}
fn invitation(dir: &Path, role: &str, session: &str) -> io::Result<String> {
    let secret = secret()?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(dir.join(role))?;
    send(
        &mut file,
        &Invitation {
            session: session.into(),
            secret: secret.clone(),
        },
    )?;
    Ok(secret)
}

pub(crate) fn private(path: &Path) -> io::Result<fs::Metadata> {
    let meta = path.symlink_metadata()?;
    if meta.uid() != geteuid().as_raw() || meta.mode() & 0o077 != 0 || meta.is_symlink() {
        return Err(denied());
    }
    Ok(meta)
}

struct Grant {
    token: Option<String>,
    active: Option<(Client, UnixStream)>,
}
struct Shared {
    session: Session,
    observer: String,
    grant: Mutex<Grant>,
    stop: AtomicBool,
    connections: AtomicUsize,
    peers: Mutex<Vec<(u64, UnixStream)>>,
}
pub struct LocalServer {
    dir: SessionDir,
    shared: Arc<Shared>,
    listener: Option<thread::JoinHandle<()>>,
}

struct SessionDir(PathBuf);
impl Drop for SessionDir {
    fn drop(&mut self) {
        for name in ["observer", "controller", "socket"] {
            let _ = fs::remove_file(self.0.join(name));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

impl LocalServer {
    /// The launcher chooses a fresh directory. Existing directories are never reused.
    pub fn bind(dir: &Path, session: Session) -> io::Result<Self> {
        DirBuilder::new().mode(0o700).create(dir)?;
        let mut dir = SessionDir(dir.to_path_buf());
        dir.0 = dir.0.canonicalize()?;
        if !private(&dir.0)?.is_dir() {
            return Err(denied());
        }
        let path = dir.0.join("socket");
        let socket = UnixListener::bind(&path)?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
        socket.set_nonblocking(true)?;
        let observer = invitation(&dir.0, "observer", &session.id)?;
        let shared = Arc::new(Shared {
            session,
            observer,
            grant: Mutex::new(Grant {
                token: None,
                active: None,
            }),
            stop: AtomicBool::new(false),
            connections: AtomicUsize::new(0),
            peers: Mutex::new(vec![]),
        });
        let state = shared.clone();
        let root = dir.0.clone();
        let listener = thread::Builder::new()
            .name("pocket-listener".into())
            .spawn(move || {
                let mut number = 0u64;
                while !state.stop.load(Ordering::Acquire) {
                    match socket.accept() {
                        Ok((stream, _)) => {
                            if state.connections.load(Ordering::Relaxed) >= 16 {
                                continue;
                            }
                            let Ok(copy) = stream.try_clone() else {
                                continue;
                            };
                            number += 1;
                            state.peers.lock().unwrap().push((number, copy));
                            let s = state.clone();
                            let path = root.clone();
                            state.connections.fetch_add(1, Ordering::Relaxed);
                            thread::spawn(move || {
                                let _ = serve(&s, stream, &path);
                                s.peers.lock().unwrap().retain(|(id, _)| *id != number);
                                s.connections.fetch_sub(1, Ordering::Relaxed);
                            });
                        }
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(10))
                        }
                        Err(_) => break,
                    }
                }
            })?;
        Ok(Self {
            dir,
            shared,
            listener: Some(listener),
        })
    }
    pub fn grant(&self) -> io::Result<()> {
        let mut lease = self.shared.grant.lock().unwrap();
        if lease.token.is_some() || lease.active.is_some() {
            return Err(denied());
        }
        lease.token = Some(invitation(
            &self.dir.0,
            "controller",
            &self.shared.session.id,
        )?);
        Ok(())
    }
    pub fn reclaim(&self) {
        let mut lease = self.shared.grant.lock().unwrap();
        lease.token = None;
        let _ = fs::remove_file(self.dir.0.join("controller"));
        if let Some((client, stream)) = lease.active.take() {
            let _ = client.revoke();
            let _ = stream.shutdown(Shutdown::Both);
        }
    }
    pub fn has_controller(&self) -> bool {
        let lease = self.shared.grant.lock().unwrap();
        lease.active.is_some() || lease.token.is_some()
    }
}

impl Drop for LocalServer {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        if let Some(task) = self.listener.take() {
            let _ = task.join();
        }
        self.reclaim();
        for (_, s) in self.shared.peers.lock().unwrap().iter() {
            let _ = s.shutdown(Shutdown::Both);
        }
    }
}

fn serve(shared: &Shared, stream: UnixStream, dir: &Path) -> io::Result<()> {
    // BSD sockets can inherit O_NONBLOCK from the listening socket.
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    let mut reader = BufReader::new(stream);
    let auth: Invitation = receive(&mut reader, 512)?;
    if auth.session != shared.session.id || auth.secret.len() != 64 {
        return Err(denied());
    }
    let mut writer = reader.get_ref().try_clone()?;
    let control = !bool::from(shared.observer.as_bytes().ct_eq(auth.secret.as_bytes()));
    let client = {
        let mut grant = shared.grant.lock().unwrap();
        if shared.stop.load(Ordering::Acquire) {
            return Err(denied());
        }
        if control
            && !grant
                .token
                .as_ref()
                .is_some_and(|t| bool::from(t.as_bytes().ct_eq(auth.secret.as_bytes())))
        {
            return Err(denied());
        }
        let client = shared.session.connect(control).map_err(|_| denied())?;
        if control {
            let copy = writer.try_clone()?;
            fs::remove_file(dir.join("controller"))?;
            grant.token = None;
            grant.active = Some((client.clone(), copy));
        }
        client
    };
    let result = (|| {
        send(&mut writer, &auth.session)?;
        reader.get_ref().set_read_timeout(None)?;
        let mut endpoint = Endpoint::attached(auth.session, client.clone(), control);
        // The reader detects EOF independently of a slow reply or in-flight step.
        let (tx, rx) = mpsc::sync_channel(4);
        thread::scope(|scope| {
            scope.spawn(move || {
                for call in rx {
                    let outcome = endpoint.call(call);
                    if send(&mut writer, &outcome).is_err() {
                        break;
                    }
                }
                let _ = writer.shutdown(Shutdown::Both);
            });
            while let Ok(call) = receive::<Call>(&mut reader, REQUEST_LIMIT) {
                if tx.try_send(call).is_err() {
                    break;
                }
            }
            let _ = client.revoke();
            let _ = reader.get_ref().shutdown(Shutdown::Both);
            drop(tx);
        });
        Ok(())
    })();
    if control {
        let mut grant = shared.grant.lock().unwrap();
        if grant
            .active
            .as_ref()
            .is_some_and(|(active, _)| active.same_connection(&client))
        {
            grant.active = None;
        }
    }
    result
}

pub struct Remote {
    reader: BufReader<UnixStream>,
    pub session: String,
}
impl Remote {
    pub fn connect(dir: &Path, control: bool) -> io::Result<Self> {
        if !private(dir)?.is_dir() {
            return Err(denied());
        }
        let role = dir.join(if control { "controller" } else { "observer" });
        let path = dir.join("socket");
        if !private(&role)?.is_file() || !private(&path)?.file_type().is_socket() {
            return Err(denied());
        }
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
            .open(role)?;
        let auth: Invitation = receive(&mut BufReader::new(file), 512)?;
        let mut stream = UnixStream::connect(path)?;
        stream.set_read_timeout(Some(TIMEOUT))?;
        stream.set_write_timeout(Some(TIMEOUT))?;
        send(&mut stream, &auth)?;
        let mut reader = BufReader::new(stream);
        let session: String = receive(&mut reader, 256)?;
        if session != auth.session {
            return Err(denied());
        }
        Ok(Self { reader, session })
    }
    pub fn shutdown_handle(&self) -> io::Result<UnixStream> {
        self.reader.get_ref().try_clone()
    }
    pub fn call(&mut self, call: Call) -> io::Result<Outcome> {
        // Once a write or read fails we cannot pair future calls with
        // replies. Close the lease instead of consuming a late response.
        let result = send(self.reader.get_mut(), &call)
            .and_then(|_| receive(&mut self.reader, RESPONSE_LIMIT));
        if result.is_err() {
            let _ = self.reader.get_ref().shutdown(Shutdown::Both);
        }
        result
    }
}
