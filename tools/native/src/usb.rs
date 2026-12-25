// SPDX-License-Identifier: MIT
//! macOS Player 01 discovery and temporary Cart Clinic session.
use crate::{
    common::*,
    protocol::{Cart, Device},
    toolchain::{override_path, which},
};
use anyhow::{bail, ensure, Context, Result};
use rustix::{
    fs::{flock, FlockOperation},
    termios::*,
};
use serde_json::json;
use std::{
    env,
    fs::{self, File},
    io::{Cursor, Read, Write},
    os::unix::{
        fs::{FileTypeExt, OpenOptionsExt},
        io::AsRawFd,
    },
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicBool, Ordering},
    thread::sleep,
    time::{Duration, Instant},
};
const IMAGE: &str = "cart_clinic_260820.fs";
const SIZE: u64 = 7180265;
const SHA: &str = "38d8e6fd06b4ff2a73375e0956eb6fe00d169eb06ecd4f3c63acc983843dcd15";

fn image() -> Result<Vec<u8>> {
    let bytes = if let Some(p) = override_path("RGB_CART_CLINIC") {
        read(p, SIZE)?
    } else {
        let data=read(env::temp_dir().join("firmware/chromatic/cartclinic/v1.2.zip"),2*SIZE)
            .context("set RGB_CART_CLINIC to the official v1.2 image or open Cart Clinic in ModRetro Updater")?;
        unpack_image(data)?
    };
    authenticate(bytes)
}
fn unpack_image(data: Vec<u8>) -> Result<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(data))?;
    zip.validate_header_consistency()?;
    let file = zip.by_name(IMAGE)?;
    ensure!(
        file.size() == SIZE
            && !file.encrypted()
            && matches!(
                file.compression(),
                zip::CompressionMethod::Stored | zip::CompressionMethod::Deflated
            ),
        "unexpected Cart Clinic image"
    );
    let mut v = Vec::new();
    file.take(SIZE + 1).read_to_end(&mut v)?;
    Ok(v)
}
fn authenticate(bytes: Vec<u8>) -> Result<Vec<u8>> {
    ensure!(
        bytes.len() as u64 == SIZE && rgb_rom::digest(&bytes) == SHA,
        "unrecognized Cart Clinic v1.2 image"
    );
    Ok(bytes)
}
fn loader() -> Result<PathBuf> {
    let path = which("openFPGALoader")?.canonicalize()?;
    let cables = probe(Command::new(&path).arg("--list-cables"), 10)?;
    check_loader(&cables)?;
    Ok(path)
}
fn check_loader(cables: &str) -> Result<()> {
    ensure!(
        cables.lines().any(|s| {
            let mut w = s.split_whitespace();
            s.to_ascii_lowercase().starts_with("gwu2x")
                && w.next().is_some_and(|n| n.eq_ignore_ascii_case("gwu2x"))
                && w.next()
                    .is_some_and(|n| n.eq_ignore_ascii_case("0x33aa:0120"))
        }),
        "openFPGALoader lacks GWU2X support"
    );
    Ok(())
}
fn ioreg(args: &[&str]) -> Result<String> {
    ensure!(
        cfg!(target_os = "macos"),
        "live cartridge access requires macOS"
    );
    probe(Command::new("/usr/sbin/ioreg").arg("-w0").args(args), 5)
}
type Nodes = (String, String);
fn pair(tree: &str) -> Result<Nodes> {
    let mut stack = vec![];
    let mut adapter = None;
    let mut player = None;
    for (id, line) in tree.lines().enumerate() {
        let Some(depth) = line.find("+-o ") else {
            continue;
        };
        while stack.last().is_some_and(|&(d, _)| d >= depth) {
            stack.pop();
        }
        let parent = stack.last().copied();
        stack.push((depth, id));
        if !line.contains("<class IOUSBHostDevice,") {
            continue;
        }
        let node = line[depth + 4..].split("  <").next().unwrap();
        let slot = if node.starts_with("GWU2X@") {
            &mut adapter
        } else if node.starts_with("Chromatic - Player ") {
            &mut player
        } else {
            continue;
        };
        let (level, hub) = parent.context("missing USB hub")?;
        ensure!(
            depth == level + 2 && slot.replace((hub, node)).is_none(),
            "ambiguous USB topology"
        );
    }
    let (a, jtag) = adapter.context("missing GWU2X")?;
    let (b, p) = player.context("missing Chromatic")?;
    ensure!(
        a == b && p.starts_with("Chromatic - Player 01@"),
        "expected Player 01 and GWU2X on one hub"
    );
    Ok((jtag.into(), p.into()))
}
fn node(tree: &str, vendor: u16, product: u16) -> Result<()> {
    ensure!(
        tree.matches("<class IOUSBHostDevice,").count() == 1,
        "ambiguous USB device"
    );
    let root = tree.split("<class IOUSBHostInterface,").next().unwrap();
    for (key, id) in [("idVendor", vendor), ("idProduct", product)] {
        let key = format!("\"{key}\" = ");
        let values: Vec<_> = root
            .lines()
            .filter_map(|s| s.split_once(&key).map(|(_, v)| v))
            .collect();
        ensure!(values == [id.to_string()], "unexpected USB {key}")
    }
    Ok(())
}
fn discover() -> Result<(Nodes, PathBuf)> {
    let nodes = pair(&ioreg(&["-p", "IOUSB"])?)?;
    node(&ioreg(&["-r", "-n", "GWU2X", "-l"])?, 0x33aa, 0x0120)?;
    let tree = ioreg(&["-r", "-n", "Chromatic - Player 01", "-l"])?;
    node(&tree, 0x374e, 0x0101)?;
    let port = serial_path(&tree)?;
    ensure!(
        fs::symlink_metadata(&port)?.file_type().is_char_device(),
        "not a character device"
    );
    Ok((nodes, port))
}
fn serial_path(tree: &str) -> Result<PathBuf> {
    let ports: Vec<_> = tree
        .lines()
        .filter_map(|s| {
            s.split_once("\"IOCalloutDevice\" = \"")?
                .1
                .strip_suffix('"')
        })
        .collect();
    ensure!(
        ports.len() == 1
            && ports[0]
                .strip_prefix("/dev/cu.usbmodem")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric())),
        "missing unique Chromatic port"
    );
    Ok(ports[0].into())
}
fn reconnect(expected: &Nodes) -> Result<PathBuf> {
    retry_discovery(expected, || {
        sleep(Duration::from_millis(500));
        discover()
    })
}
fn retry_discovery(
    expected: &Nodes,
    mut next: impl FnMut() -> Result<(Nodes, PathBuf)>,
) -> Result<PathBuf> {
    for _ in 0..20 {
        if let Ok((nodes, p)) = next() {
            ensure!(&nodes == expected, "Chromatic USB location changed");
            return Ok(p);
        }
    }
    bail!("Player 01 did not reappear on the original hub")
}
pub fn doctor() -> Result<bool> {
    let mut status = json!({});
    let mut ready = true;
    for (name, result) in [
        ("USB", discover().map(|v| json!(v))),
        ("loader", loader().map(|p| json!(p))),
        ("image", image().map(|_| json!(IMAGE))),
    ] {
        ready &= result.is_ok();
        status[name] =
            json!({"ok":result.is_ok(),"detail":result.unwrap_or_else(|e|json!(format!("{e:#}")))})
    }
    println!("{}", serde_json::to_string_pretty(&status)?);
    Ok(ready)
}
fn serial(path: &Path) -> Result<File> {
    let f = File::options()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW | libc::O_NOCTTY)
        .open(path)?;
    ensure!(
        f.metadata()?.file_type().is_char_device(),
        "not a serial device"
    );
    // SAFETY: the descriptor is live and TIOCEXCL has no pointer argument.
    if unsafe { libc::ioctl(f.as_raw_fd(), libc::TIOCEXCL as _) } < 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    let mut attrs = tcgetattr(&f)?;
    attrs.make_raw();
    attrs.control_modes = ControlModes::CS8 | ControlModes::CREAD | ControlModes::CLOCAL;
    attrs.set_speed(115200)?;
    tcsetattr(&f, OptionalActions::Now, &attrs)?;
    tcflush(&f, QueueSelector::IFlush)?;
    Ok(f)
}
fn exchange(f: &File, req: &[u8]) -> Result<Vec<u8>> {
    exchange_until(f, req, Instant::now() + Duration::from_secs(3))
}
fn exchange_until(mut f: &File, req: &[u8], deadline: Instant) -> Result<Vec<u8>> {
    let mut reply = vec![0; req.len()];
    let (mut sent, mut got) = (0, 0);
    while got < req.len() {
        let left = deadline
            .checked_duration_since(Instant::now())
            .context("Cart Clinic timed out")?;
        let writing = sent < req.len();
        let mut fd = libc::pollfd {
            fd: f.as_raw_fd(),
            events: if writing { libc::POLLOUT } else { libc::POLLIN },
            revents: 0,
        };
        // SAFETY: poll has one initialized, live descriptor for the entire call.
        let n = unsafe { libc::poll(&mut fd, 1, left.as_millis().max(1) as i32) };
        ensure!(
            n == 1 && fd.revents & fd.events != 0,
            "Cart Clinic timed out or disconnected"
        );
        let n = if writing {
            f.write(&req[sent..])?
        } else {
            f.read(&mut reply[got..])?
        };
        ensure!(n > 0, "Chromatic disconnected");
        if writing {
            sent += n
        } else {
            got += n
        }
    }
    Ok(reply)
}
fn cleanup<T>(body: impl FnOnce() -> Result<T>, reset: impl FnOnce() -> Result<()>) -> Result<T> {
    let result = body();
    if let Err(e) = reset() {
        let reason = result.err().map(|v| format!("{v:#}. ")).unwrap_or_default();
        bail!("{reason}Could not confirm FPGA reset ({e:#}). Power-cycle the Chromatic.")
    }
    result
}
fn exclusive_lock(path: &Path) -> Result<File> {
    let lock = File::options()
        .append(true)
        .create(true)
        .mode(0o600)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW | libc::O_NOCTTY)
        .open(path)?;
    ensure!(lock.metadata()?.is_file(), "invalid cartridge lock");
    flock(&lock, FlockOperation::NonBlockingLockExclusive)
        .context("another cartridge operation is running")?;
    Ok(lock)
}
fn reset_if_present(
    expected: &Nodes,
    current: &Nodes,
    reset: impl FnOnce() -> Result<()>,
) -> Result<()> {
    ensure!(current == expected, "Player or adapter moved");
    reset()
}
pub fn session<T>(body: impl FnOnce(&mut dyn Device, &AtomicBool) -> Result<T>) -> Result<T> {
    ensure!(
        cfg!(target_os = "macos"),
        "live cartridge access requires macOS"
    );
    let program = loader()?;
    let payload = image()?;
    let path = home()?.join("Library/Caches/rgb-chromatic.lock");
    let _lock = exclusive_lock(&path)?;
    let tmp = tempfile::tempdir()?;
    let image = tmp.path().join(IMAGE);
    fs::write(&image, payload)?;
    let nodes = discover()?.0;
    let loader = || {
        let mut c = Command::new(&program);
        c.args(["--cable", "gwu2x"]);
        c
    };
    let stop = crate::launch::interrupted()?;
    eprintln!("Starting temporary Cart Clinic session. Keep USB and power connected.");
    cleanup(
        || {
            probe(loader().arg("--write-sram").arg(image), 45)?;
            sleep(Duration::from_secs(1));
            let f = serial(&reconnect(&nodes)?)?;
            ensure!(!stop.load(Ordering::Relaxed), "cancelled");
            body(&mut Cart(|req: &[u8]| exchange(&f, req)), &stop)
        },
        || {
            reset_if_present(&nodes, &pair(&ioreg(&["-p", "IOUSB"])?)?, || {
                probe(loader().arg("--reset"), 20)?;
                reconnect(&nodes)?;
                Ok(())
            })
        },
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn topology() {
        let tree="+-o Hub\n  +-o GWU2X@1  <class IOUSBHostDevice,\n  +-o Chromatic - Player 01@2  <class IOUSBHostDevice,";
        assert!(pair(tree).is_ok());
        for t in [
            tree.repeat(2),
            tree.replace("01@", "02@"),
            tree.replace("\n  +-o Chromatic", "\n+-o Other\n  +-o Chromatic"),
        ] {
            assert!(pair(&t).is_err())
        }
        assert!(node("<class IOUSBHostDevice,\n\"idVendor\" = 1\n<class IOUSBHostInterface,\n\"idProduct\" = 2",1,2).is_err())
    }
    #[test]
    fn reset_reports_both_errors() {
        let e = cleanup::<()>(|| bail!("write failed"), || bail!("moved"))
            .unwrap_err()
            .to_string();
        assert!(e.contains("write failed") && e.contains("moved") && e.contains("Power-cycle"))
    }
    #[test]
    fn partial_serial() -> Result<()> {
        let (a, mut b) = std::os::unix::net::UnixStream::pair()?;
        let worker = std::thread::spawn(move || {
            let mut r = [0; 4];
            b.read_exact(&mut r).unwrap();
            b.write_all(&r[..2]).unwrap();
            sleep(Duration::from_millis(2));
            b.write_all(&r[2..]).unwrap();
            // Keep the peer connected until the reader has collected both
            // fragments. Only the second exchange should race a closed port.
            b
        });
        let f = File::from(std::os::fd::OwnedFd::from(a));
        assert_eq!(exchange(&f, b"test")?, b"test");
        drop(worker.join().unwrap());
        assert!(exchange(&f, b"test").is_err());
        Ok(())
    }

    #[test]
    fn offline_device_gates() -> Result<()> {
        check_loader("gwu2x 0x33aa:0120\n")?;
        assert!(check_loader("gwu2x 0x33aa:01200").is_err());
        let port = r#""IOCalloutDevice" = "/dev/cu.usbmodem01""#;
        assert!(serial_path(port).is_ok());
        assert!(serial_path(&format!("{port}\n{port}")).is_err());
        assert!(serial_path(&port.replace("usbmodem01", "other")).is_err());
        assert!(authenticate(vec![0; SIZE as usize]).is_err());
        assert!(unpack_image(vec![0; 128]).is_err());
        let mut zip = zip::ZipWriter::new(Cursor::new(vec![]));
        zip.start_file(IMAGE, zip::write::SimpleFileOptions::default())?;
        zip.write_all(b"short")?;
        assert!(unpack_image(zip.finish()?.into_inner()).is_err());
        Ok(())
    }
    #[test]
    fn lock_exclusion_and_links() -> Result<()> {
        let d = tempfile::tempdir()?;
        let p = d.path().join("operation.lock");
        let held = exclusive_lock(&p)?;
        assert!(exclusive_lock(&p).is_err());
        drop(held);
        let link = d.path().join("link");
        std::os::unix::fs::symlink(&p, &link)?;
        assert!(exclusive_lock(&link).is_err());
        let fifo = d.path().join("fifo");
        assert!(Command::new("mkfifo").arg(&fifo).status()?.success());
        assert!(exclusive_lock(&fifo).is_err());
        assert!(serial(&p).is_err());
        Ok(())
    }
    #[test]
    fn reset_and_reconnect_identity() {
        let a = ("adapter1".to_string(), "player1".to_string());
        let b = ("adapter1".to_string(), "player2".to_string());
        let mut calls = 0;
        assert!(retry_discovery(&a, || {
            calls += 1;
            bail!("absent")
        })
        .is_err());
        assert_eq!(calls, 20);
        assert!(retry_discovery(&a, || Ok((b.clone(), "port".into()))).is_err());
        let mut resets = 0;
        for now in [&a, &b] {
            assert!(cleanup::<()>(
                || bail!("serial failed"),
                || reset_if_present(&a, now, || {
                    resets += 1;
                    Ok(())
                })
            )
            .is_err());
        }
        assert_eq!(resets, 1);
    }
    #[test]
    fn serial_timeout() -> Result<()> {
        let (a, _silent) = std::os::unix::net::UnixStream::pair()?;
        let f = File::from(std::os::fd::OwnedFd::from(a));
        assert!(exchange_until(&f, b"ping", Instant::now() + Duration::from_millis(5)).is_err());
        Ok(())
    }
}
