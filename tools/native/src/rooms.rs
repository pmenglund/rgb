// SPDX-License-Identifier: MIT
use crate::common::*;
use anyhow::{ensure, Context, Result};
use base64::{
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
    Engine,
};
use rgb_rom::digest;
use rustix::fs::{openat, renameat, unlinkat, AtFlags, Mode, OFlags, CWD};
use serde_json::{json, Value};
use std::{collections::HashSet, fs::File, io::Write, os::fd::OwnedFd, path::Path};

pub fn nonce() -> Result<String> {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b)?;
    Ok(URL_SAFE_NO_PAD.encode(b))
}

pub(crate) const FLAGS: OFlags = OFlags::RDONLY
    .union(OFlags::NOFOLLOW)
    .union(OFlags::NONBLOCK)
    .union(OFlags::NOCTTY)
    .union(OFlags::CLOEXEC);
pub(crate) fn load(dir: &OwnedFd, n: &str) -> Result<Vec<u8>> {
    bounded(File::from(openat(dir, n, FLAGS, Mode::empty())?), 1048576)
}
fn world(data: &[u8]) -> Result<Vec<(String, Vec<String>)>> {
    let mut order = vec![];
    let mut names = HashSet::new();
    let entries: Vec<Value> = serde_json::from_slice(data)?;
    ensure!((1..=32).contains(&entries.len()), "expected 1..32 rooms");
    for entry in entries {
        let mut fields: Vec<String> = if let Some(name) = entry.as_str() {
            vec![name.into()]
        } else {
            serde_json::from_value(entry)?
        };
        ensure!(!fields.is_empty(), "missing room name");
        let name = fields.remove(0);
        ensure!(
            simple(&name, 64) && names.insert(name.to_ascii_lowercase()),
            "invalid or duplicate room"
        );
        let mut roles = HashSet::new();
        ensure!(
            fields.len() <= 360
                && fields.iter().all(|s| s.len() <= 32
                    && s.starts_with(|c: char| c.is_ascii_lowercase())
                    && s.bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
                    && roles.insert(s)),
            "invalid or duplicate object"
        );
        order.push((name, fields));
    }
    Ok(order)
}
fn validate(room: &Value, world: bool, roles: &[String]) -> Result<()> {
    ensure!(
        room.as_object()
            .is_some_and(|o| o.keys().all(|k| k == "rows" || (world && k == "objects"))),
        "unexpected room format"
    );
    let rows: [String; 18] = serde_json::from_value(room["rows"].clone())?;
    let wall = |x: usize, y: usize| matches!(rows[y].as_bytes()[x], b'1' | b'7');
    for (y, row) in rows.iter().enumerate() {
        ensure!(
            row.len() == 20
                && row.bytes().enumerate().all(|(x, b)| {
                    if x == 0 || x == 19 || y == 0 || y == 17 {
                        wall(x, y)
                    } else if world {
                        (b as char).is_digit(32)
                    } else {
                        matches!(b, b'0' | b'1' | b'3'..=b'7')
                    }
                }),
            "expected 18 rows of 20 tiles enclosed by walls or pillars"
        )
    }
    let empty = json!({});
    let objects = room
        .get("objects")
        .unwrap_or(&empty)
        .as_object()
        .context("missing objects")?;
    ensure!(
        objects.len() == roles.len() && roles.iter().all(|n| objects.contains_key(n)),
        "object names must match world.json"
    );
    let mut occupied = HashSet::new();
    for (name, pos) in objects {
        let [x, y]: [usize; 2] = serde_json::from_value(pos.clone())?;
        ensure!(
            (1..19).contains(&x)
                && (1..17).contains(&y)
                && !wall(x, y)
                && occupied.insert((x, y))
                && (name != "bat" || y <= 8)
                && (name != "chest" || !wall(x + 1, y))
                && (x, y) != (17, 1)
                && !(y == 9
                    && matches!(
                        (name.as_str(), x),
                        ("hero", 1 | 18) | ("key", 18) | ("chest", 1)
                    )),
            "move {name} onto clear floor away from the arch and inventory"
        );
    }
    Ok(())
}
// A child process can temporarily inherit the open file description between
// fork and exec. Explicitly release the lock even while that copy is live.
pub(crate) struct DirectoryLock<'a>(&'a OwnedFd);
impl<'a> DirectoryLock<'a> {
    pub(crate) fn acquire(fd: &'a OwnedFd) -> Result<Self> {
        rustix::fs::flock(fd, rustix::fs::FlockOperation::NonBlockingLockExclusive)?;
        Ok(Self(fd))
    }
}
impl Drop for DirectoryLock<'_> {
    fn drop(&mut self) {
        let _ = rustix::fs::flock(self.0, rustix::fs::FlockOperation::Unlock);
    }
}

const CHARACTER: &str = "metasprite.json";

fn character(bytes: &[u8]) -> Result<Value> {
    let doc = parse(bytes)?;
    rgb_rom::metasprite::descriptor(&doc).map_err(|e| anyhow::anyhow!("{e}"))?;
    Ok(doc)
}

pub struct Rooms {
    assets: OwnedFd,
    rooms: OwnedFd,
    world: bool,
    order: Vec<(String, Vec<String>)>,
}
impl Rooms {
    pub fn open(path: &Path) -> Result<Self> {
        let assets = openat(CWD, path, FLAGS | OFlags::DIRECTORY, Mode::empty())?;
        let rooms = openat(&assets, "rooms", FLAGS | OFlags::DIRECTORY, Mode::empty())?;
        let (order, world) = match openat(&assets, "world.json", FLAGS, Mode::empty()) {
            Ok(f) => (world(&bounded(f.into(), 1048576)?)?, true),
            Err(rustix::io::Errno::NOENT) => (vec![("start".into(), vec![])], false),
            Err(e) => return Err(e.into()),
        };
        Ok(Self {
            assets,
            rooms,
            world,
            order,
        })
    }
    fn document(&self, name: &str, roles: &[String]) -> Result<Value> {
        let data = load(&self.rooms, &format!("{name}.json"))?;
        let room = parse(&data)?;
        validate(&room, self.world, roles)?;
        Ok(json!({"name":name,"room":room,"revision":digest(&data)}))
    }
    pub fn snapshot(&self) -> Result<Value> {
        let mut art = json!({});
        let mut image = |name: &str| -> Result<String> {
            let bytes = load(&self.assets, name)?;
            art[name] = digest(&bytes).into();
            Ok(format!("data:image/png;base64,{}", STANDARD.encode(bytes)))
        };
        let tiles = image("tiles.png")?;
        let sprites = self.world.then(|| image("sprites.png")).transpose()?;
        let player = (!self.world).then(|| image("player.png")).transpose()?;
        let mut actor = Value::Null;
        if self.world {
            match openat(&self.assets, CHARACTER, FLAGS, Mode::empty()) {
                Ok(file) => {
                    let bytes = bounded(file.into(), 1048576)?;
                    actor = character(&bytes)?;
                    art[CHARACTER] = digest(&bytes).into();
                }
                Err(rustix::io::Errno::NOENT) => (),
                Err(e) => return Err(e.into()),
            }
        }
        let docs = self
            .order
            .iter()
            .map(|(n, r)| self.document(n, r))
            .collect::<Result<Vec<_>>>()?;
        Ok(
            json!({"rooms":docs,"tiles":tiles,"sprites":sprites,"player":player,"art":art,"metasprite":actor}),
        )
    }

    fn paint(&self, body: &Value) -> Result<Option<Value>> {
        let name = body["sheet"].as_str().context("missing sheet")?;
        if name == CHARACTER && self.world {
            let _guard = DirectoryLock::acquire(&self.assets)?;
            let before = load(&self.assets, name)?;
            ensure!(
                body.as_object().is_some_and(|o| o.len() == 4) && body["revision"].is_string(),
                "invalid character edit"
            );
            if body["revision"] != digest(&before) {
                return Ok(None);
            }
            let mut doc = character(&before)?;
            let tile: usize = serde_json::from_value(body["tile"].clone())?;
            let mut frame = doc["frames"][tile]
                .as_str()
                .context("unknown frame")?
                .as_bytes()
                .to_vec();
            let edits = body["pixels"]
                .as_str()
                .context("expected pixels")?
                .as_bytes();
            ensure!(edits.len() == frame.len(), "wrong frame dimensions");
            for (pixel, &edit) in frame.iter_mut().zip(edits) {
                if edit != b'.' {
                    ensure!(matches!(edit, b'0'..=b'3'), "invalid shade");
                    *pixel = edit;
                }
            }
            doc["frames"][tile] = String::from_utf8(frame)?.into();
            let bytes = rgb_rom::pretty(&doc).map_err(|e| anyhow::anyhow!("{e}"))?;
            crate::studio::write(&self.assets, name, bytes.as_bytes(), Some(&before))?;
            return Ok(Some(
                json!({"revision":digest(bytes.as_bytes()),"metasprite":doc}),
            ));
        }
        let width: usize = match (name, self.world) {
            ("tiles.png", true) => 256,
            ("tiles.png", false) | ("sprites.png", true) => 64,
            ("player.png", false) => 8,
            _ => anyhow::bail!("unknown sheet"),
        };
        let tile: usize = serde_json::from_value(body["tile"].clone())?;
        let pixels = body["pixels"]
            .as_str()
            .context("expected pixels")?
            .as_bytes();
        ensure!(
            body.as_object().is_some_and(|o| o.len() == 4)
                && body["revision"].is_string()
                && tile < width / 8
                && !(name == "tiles.png" && !self.world && tile == 2)
                && pixels.len() == 64
                && pixels.iter().all(|p| matches!(p, b'.' | b'0'..=b'3')),
            "invalid tile edit"
        );
        let _guard = DirectoryLock::acquire(&self.assets)?;
        let before = load(&self.assets, name)?;
        if body["revision"] != digest(&before) {
            return Ok(None);
        }
        let mut rgb =
            rgb_rom::pixels(&before, width as u32, 8).map_err(|e| anyhow::anyhow!("{e}"))?;
        for (i, &shade) in pixels.iter().enumerate() {
            if shade == b'.' {
                continue;
            }
            let offset = 3 * (i / 8 * width + tile * 8 + i % 8);
            rgb[offset..offset + 3].fill(255 - (shade - b'0') * 85);
        }
        let mut bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut bytes, width as u32, 8);
            encoder.set_color(png::ColorType::Rgb);
            let mut writer = encoder.write_header()?;
            writer.write_image_data(&rgb)?;
            writer.finish()?;
        }
        crate::studio::write(&self.assets, name, &bytes, Some(&before))?;
        Ok(Some(
            json!({"revision":digest(&bytes),"image":format!("data:image/png;base64,{}", STANDARD.encode(bytes))}),
        ))
    }
    pub fn save(&self, body: &Value) -> Result<Option<Value>> {
        if body.get("sheet").is_some() {
            return self.paint(body);
        }
        ensure!(
            body.as_object().is_some_and(|o| o.len() == 3) && body["revision"].is_string(),
            "invalid edit"
        );
        let (name, roles) = self
            .order
            .iter()
            .find(|(n, _)| body["name"] == *n)
            .context("unknown room")?;
        // Serialize independent native editor processes on the same directory.
        // Use a fresh file description so dropping it releases this save's lock.
        let lock = openat(&self.rooms, ".", FLAGS | OFlags::DIRECTORY, Mode::empty())?;
        let _guard = DirectoryLock::acquire(&lock)?;
        let before = self.document(name, roles)?;
        validate(&body["room"], self.world, roles)?;
        if before["revision"] != body["revision"] {
            return Ok(None);
        }
        let bytes = rgb_rom::pretty(&body["room"]).map_err(|e| anyhow::anyhow!("{e}"))?;
        let tmp = format!(".edit-{}", nonce()?);
        let mut f = File::from(openat(
            &self.rooms,
            tmp.as_str(),
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::from_raw_mode(0o600),
        )?);
        let result = (|| {
            f.write_all(bytes.as_bytes())?;
            f.sync_all()?;
            if before != self.document(name, roles)? {
                return Ok(None);
            }
            renameat(
                &self.rooms,
                tmp.as_str(),
                &self.rooms,
                format!("{name}.json"),
            )?;
            Ok(Some(json!({"revision":digest(bytes.as_bytes())})))
        })();
        if !matches!(result, Ok(Some(_))) {
            let _ = unlinkat(&self.rooms, tmp.as_str(), AtFlags::empty());
        }
        result
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn paint_character_preserves_other_poses_and_checks_revision() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let p = dir.path();
        fs::create_dir(p.join("rooms"))?;
        fs::write(p.join("world.json"), r#"["start"]"#)?;
        fs::write(
            p.join("rooms/start.json"),
            include_bytes!("../../../examples/pressure-plate-rom/templates/blank.json"),
        )?;
        for file in ["tiles.png", "sprites.png"] {
            fs::write(p.join(file), b"fixture")?;
        }
        let doc = json!({"width":16,"height":8,"hitbox":[0,0,8,8],"ticks":3,"frames":["1".repeat(128),"0".repeat(128)]});
        fs::write(p.join(CHARACTER), serde_json::to_vec(&doc)?)?;
        let rooms = Rooms::open(p)?;
        let snap = rooms.snapshot()?;
        let mut req = json!({"sheet":CHARACTER,"tile":1,"pixels":".".repeat(127)+"3","revision":snap["art"][CHARACTER]});
        for (k, v) in [
            ("pixels", json!(".".repeat(64))),
            ("tile", json!(2)),
            ("pixels", json!("4".repeat(128))),
        ] {
            let mut invalid = req.clone();
            invalid[k] = v;
            assert!(rooms.save(&invalid).is_err());
        }
        let result = rooms.save(&req)?.unwrap();
        assert_eq!(result["metasprite"]["frames"][0], doc["frames"][0]);
        assert_eq!(result["metasprite"]["frames"][1], "0".repeat(127) + "3");
        assert!(rooms.save(&req)?.is_none());
        req["revision"] = result["revision"].clone();
        fs::remove_file(p.join(CHARACTER))?;
        std::os::unix::fs::symlink(p.join("world.json"), p.join(CHARACTER))?;
        assert!(rooms.snapshot().is_err());
        assert!(rooms.save(&req).is_err());
        Ok(())
    }
    #[test]
    fn conflicts_and_links() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let p = dir.path();
        fs::create_dir(p.join("rooms"))?;
        let start = p.join("rooms/start.json");
        fs::write(
            &start,
            include_bytes!("../../../examples/pressure-plate-rom/templates/blank.json"),
        )?;
        fs::write(
            p.join("tiles.png"),
            include_bytes!("../../../examples/pressure-plate-rom/templates/tiles.png"),
        )?;
        fs::write(
            p.join("player.png"),
            include_bytes!("../../../examples/pressure-plate-rom/templates/player.png"),
        )?;
        let rooms = Rooms::open(p)?;
        let snap = rooms.snapshot()?;
        let mut paint = json!({"sheet":"player.png","revision":snap["art"]["player.png"],"tile":0,"pixels":"2".repeat(64)});
        assert!(rooms.save(&paint)?.is_some());
        assert!(rooms.save(&paint)?.is_none());
        assert_eq!(
            rgb_rom::pixels(&fs::read(p.join("player.png"))?, 8, 8).unwrap(),
            vec![85; 192]
        );
        paint["tile"] = json!(1);
        assert!(rooms.save(&paint).is_err());
        paint["sheet"] = json!("../player.png");
        assert!(rooms.save(&paint).is_err());
        let mut edit = snap["rooms"][0].clone();
        edit["room"]["rows"][1] = "13000000000000000001".into();
        assert!(rooms.save(&edit)?.is_some());
        assert!(rooms.save(&edit)?.is_none());
        edit["name"] = "../x".into();
        assert!(rooms.save(&edit).is_err());
        fs::remove_file(&start)?;
        std::os::unix::fs::symlink(p.join("tiles.png"), start)?;
        assert!(rooms.snapshot().is_err());
        Ok(())
    }
    #[test]
    fn lock_lifetime_is_independent_of_inherited_descriptors() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let open = || openat(CWD, tmp.path(), FLAGS | OFlags::DIRECTORY, Mode::empty());
        let first = open()?;
        let second = open()?;
        let guard = DirectoryLock::acquire(&first)?;
        let _inherited = rustix::io::dup(&first)?;
        assert!(DirectoryLock::acquire(&second).is_err());
        drop(guard);
        drop(first);
        let _next = DirectoryLock::acquire(&second)?;
        Ok(())
    }
    #[test]
    fn reject_unsafe_names() {
        for data in [r#"[".."]"#, r#"["a","A"]"#, r#"[["a","hero","hero"]]"#] {
            assert!(world(data.as_bytes()).is_err())
        }
    }
}
