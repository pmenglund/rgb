//! Compile a single atomic Studio document to pointer-free SM83 assets.
// SPDX-License-Identifier: MIT
use crate::Result;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

const KINDS: [&str; 6] = ["door", "switch", "pickup", "npc", "enemy", "beacon"];
const FONT: &str = " ABCDEFGHIJKLMNOPQRSTUVWXYZ.!?-:";

pub(crate) fn fields(v: &Value, names: &[&str]) -> Result<()> {
    if !v
        .as_object()
        .is_some_and(|o| o.len() == names.len() && names.iter().all(|k| o.contains_key(*k)))
    {
        return Err(format!("expected fields {}", names.join(", ")).into());
    }
    Ok(())
}
pub(crate) fn byte(v: &Value, key: &str) -> Result<u8> {
    v[key]
        .as_u64()
        .and_then(|n| u8::try_from(n).ok())
        .ok_or_else(|| format!("invalid {key}, expected a byte").into())
}
pub(crate) fn list<'a>(v: &'a Value, k: &str) -> Result<&'a [Value]> {
    v[k].as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| format!("expected {k} list").into())
}
fn spawn(v: &Value) -> Result<[u8; 2]> {
    Ok(serde_json::from_value(v["spawn"].clone())?)
}
#[derive(Clone, Copy)]
struct Layout {
    start: usize,
    width: usize,
    height: usize,
}
impl Layout {
    fn clear(self, cells: &[u8], [x, y]: [u8; 2]) -> bool {
        usize::from(x) < self.width
            && usize::from(y) < self.height
            && !matches!(
                cells[self.start + usize::from(y) * self.width + usize::from(x)],
                1 | 7
            )
    }
}
pub(crate) fn script(v: &Value, key: &str, lines: &mut Vec<u8>, limit: usize) -> Result<u8> {
    let message = v[key].as_str().ok_or("expected dialogue text")?;
    if message.is_empty() {
        return Ok(0);
    }
    let first = 1 + lines.len() / 33;
    let mut pages = message.split('|').peekable();
    while let Some(page) = pages.next() {
        if page.is_empty() || page.len() > 32 || lines.len() >= limit * 33 {
            return Err(format!(
                "use up to {limit} nonempty pages of 32 characters; separate pages with |"
            )
            .into());
        }
        let mut result = [40; 32];
        for (out, c) in result.iter_mut().zip(page.chars()) {
            *out += FONT.find(c).ok_or("use uppercase A-Z, space or .!?-:")? as u8;
        }
        lines.extend(result);
        lines.push(u8::from(pages.peek().is_some()));
    }
    Ok(first as u8)
}
pub struct Assets {
    pub tiles: Vec<u8>,
    pub cells: Vec<u8>,
    pub objects: Vec<u8>,
}

pub fn compile(data: &[u8]) -> Result<Assets> {
    compile_rooms(data, false)
}

/// Studio can edit the terrain of custom, scripted 80-column games.
/// Never pass their layout to a stock cartridge renderer.
pub fn validate_editor(data: &[u8]) -> Result<()> {
    compile_rooms(data, true).map(|_| ())
}

fn compile_rooms(data: &[u8], editor: bool) -> Result<Assets> {
    let world: Value = serde_json::from_slice(data)?;
    let linked = world["version"] == 3;
    let world = if linked {
        if data.len() > 131072 {
            return Err("Studio file exceeds 128 KiB".into());
        }
        crate::objects::resolve(&world)?
    } else {
        world
    };
    let banked = world["version"] == 2;
    let (limit, pages) = if banked { (24, 128) } else { (12, 64) };
    let mut keys = vec!["version", "art", "rooms", "frames", "ticks"];
    if banked {
        keys.push("next_id");
    }
    fields(&world, &keys)?;
    let rooms = list(&world, "rooms")?;
    let art = list(&world, "art")?;
    let frames = byte(&world, "frames")?;
    let ticks = byte(&world, "ticks")?;
    if (!banked && world["version"] != 1)
        || !(1..=limit).contains(&rooms.len())
        || art.len() != 72
        || !(1..=4).contains(&frames)
        || !(1..=32).contains(&ticks)
    {
        return Err(format!(
            "Studio requires 1..{limit} rooms, 72 tiles, 1..4 frames and 1..32 ticks"
        )
        .into());
    }
    let mut tiles = vec![];
    for picture in art {
        let pixels = picture
            .as_str()
            .filter(|s| s.len() == 64 && s.bytes().all(|c| matches!(c, b'0'..=b'3')))
            .ok_or("expected 64 two-bit pixels")?;
        for row in pixels.as_bytes().as_chunks::<8>().0 {
            for shift in 0..=1 {
                tiles.push(row.iter().fold(0, |b, p| (b << 1) | ((p >> shift) & 1)));
            }
        }
    }
    let mut ids = HashSet::new();
    let mut names = HashMap::new();
    let mut cells = vec![];
    let mut layouts = vec![];
    let mut occupied = HashSet::new();
    for (id, r) in rooms.iter().enumerate() {
        if banked {
            fields(r, &["id", "name", "rows", "spawn", "objects"])?;
            let stable = byte(r, "id")?;
            if stable >= byte(&world, "next_id")? || !ids.insert(stable) {
                return Err("room IDs must be unique bytes below next_id".into());
            }
        } else {
            fields(r, &["name", "rows", "spawn", "objects"])?;
        }
        let name = r["name"].as_str().ok_or("missing room name")?;
        if name.trim().is_empty()
            || name.trim() != name
            || name.len() > 24
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b" -_".contains(&c))
            || names.insert(name.to_ascii_lowercase(), id).is_some()
        {
            return Err("use unique room names of 1..24 letters, spaces, digits, - or _".into());
        }
        let rows = list(r, "rows")?;
        let width = rows.first().and_then(Value::as_str).map_or(0, str::len);
        let height = rows.len();
        let scripted =
            editor && linked && (width, height) == (80, 18) && list(r, "objects")?.is_empty();
        if !scripted
            && (width, height) != (20, 18)
            && (!linked || !(20..=32).contains(&width) || !(18..=32).contains(&height))
        {
            return Err(format!(
                "{name}: expected a 20 × 18 screen or an Objects map up to 32 × 32"
            )
            .into());
        }
        if list(r, "objects")?.len() > 8 {
            return Err(format!("{name}: expected up to 8 objects").into());
        }
        let layout = Layout {
            start: cells.len(),
            width,
            height,
        };
        layouts.push(layout);
        for (y, row) in rows.iter().enumerate() {
            for (x, c) in row
                .as_str()
                .filter(|s| s.len() == width)
                .ok_or("room rows must have the same width")?
                .bytes()
                .enumerate()
            {
                let t = (c as char).to_digit(32).ok_or("invalid tile")? as u8;
                if (x == 0 || x + 1 == width || y == 0 || y + 1 == height) && !matches!(t, 1 | 7) {
                    return Err(format!("{name}: enclose the room with walls").into());
                }
                cells.push(t);
            }
        }
        let start = spawn(r)?;
        if !layout.clear(&cells, start) {
            return Err(format!("{name}: blocked spawn").into());
        }
        for obj in list(r, "objects")? {
            let pos = [byte(obj, "x")?, byte(obj, "y")?];
            if !layout.clear(&cells, pos) || pos == start || !occupied.insert((id, pos)) {
                return Err(format!("{name}: occupied or blocked object at {pos:?}").into());
            }
        }
    }
    // Room records start with a spawn, then eight ten-byte object slots.
    // Text indices reference chains of 32-tile pages after the last room.
    let mut objects = vec![rooms.len() as u8, frames, ticks];
    let mut lines = vec![];
    for (id, r) in rooms.iter().enumerate() {
        let start = spawn(r)?;
        objects.extend(start);
        for (slot, obj) in list(r, "objects")?.iter().enumerate() {
            let problem = |field: &str, message: &str| {
                format!(
                    "{} object {} ({}): {field}: {message}",
                    r["name"].as_str().unwrap(),
                    slot + 1,
                    obj["kind"].as_str().unwrap_or("unknown")
                )
            };
            fields(
                obj,
                &[
                    "kind", "x", "y", "tile", "need", "give", "target", "text", "locked",
                ],
            )?;
            let kind = KINDS
                .iter()
                .position(|s| obj["kind"] == *s)
                .ok_or("unknown object kind")? as u8
                + 1;
            let (x, y, tile) = (byte(obj, "x")?, byte(obj, "y")?, byte(obj, "tile")?);
            let need = byte(obj, "need")?;
            let give = byte(obj, "give")?;
            let target = obj["target"].as_str().ok_or("expected destination")?;
            if tile > 30
                || (matches!(kind, 2 | 3) && give == 0)
                || (kind != 1 && !target.is_empty())
            {
                return Err(
                    "invalid tile, empty switch/pickup mask or unexpected destination".into(),
                );
            }
            let dest = if kind == 1 {
                *names.get(&target.to_ascii_lowercase()).ok_or_else(|| {
                    problem(
                        "target",
                        &format!("missing room {target}, choose an existing room"),
                    )
                })?
            } else {
                id
            };
            if kind == 5
                && (usize::from(x) + 3 >= layouts[id].width
                    || (1..=2).any(|i| {
                        !layouts[id].clear(&cells, [x + i, y])
                            || occupied.contains(&(id, [x + i, y]))
                            || start == [x + i, y]
                    }))
            {
                return Err("enemies need two clear cells to their right".into());
            }
            let yes = script(obj, "text", &mut lines, pages)
                .map_err(|err| problem("text", &err.to_string()))?;
            let no = script(obj, "locked", &mut lines, pages)
                .map_err(|err| problem("locked", &err.to_string()))?;
            if matches!(kind, 1 | 6) && need & give != 0 {
                return Err(problem(
                    "need/give",
                    "a lamp cannot be both on and off, remove the overlap",
                )
                .into());
            }
            if kind == 1 && rooms[dest]["name"] != target {
                return Err(problem("target", "match destination capitalization").into());
            }
            objects.extend([kind, x, y, tile, need, give, dest as u8, yes, no, 0]);
        }
        objects.resize(3 + (id + 1) * 82, 0);
        // Reserved byte in the first slot, even for a room without actors.
        // A v1 document copied into a new game still uses ordinal IDs.
        let base = 3 + id * 82;
        objects[base + 11] = if banked { byte(r, "id")? } else { id as u8 };
        // Spare bytes of slots 2–5 describe all maps in a scrolling game.
        // Single-screen games retain the original bytes and fast path.
        if cells.len() != rooms.len() * 360 {
            let layout = layouts[id];
            let [lo, hi] = u16::try_from(layout.start)?.to_le_bytes();
            objects[base + 21] = lo;
            objects[base + 31] = hi;
            objects[base + 41] = layout.width as u8;
            objects[base + 51] = layout.height as u8;
        }
    }
    objects.extend(lines);
    if cells.len() + objects.len() > 16384 {
        return Err("map and dialogue bank exceeds 16 KiB".into());
    }
    Ok(Assets {
        tiles,
        cells,
        objects,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn world() -> Value {
        let mut rows = vec![format!("1{}1", "0".repeat(18)); 18];
        rows[0] = "1".repeat(20);
        rows[17] = rows[0].clone();
        let door = json!({"kind":"door","x":5,"y":8,"tile":8,"need":1,"give":2,
                          "target":"B","text":"ON|GO","locked":"WAIT"});
        json!({"version":1,"frames":2,"ticks":8,"art":vec!["01230123".repeat(8);72],
            "rooms":[{"name":"A","rows":rows,"spawn":[2,2],"objects":[door]},
                     {"name":"B","rows":rows,"spawn":[4,4],"objects":[]}]})
    }

    #[test]
    fn links_and_branch_pages() {
        let assets = compile(world().to_string().as_bytes()).unwrap();
        assert_eq!(assets.tiles.len(), 72 * 16);
        assert_eq!(&assets.tiles[..2], &[0x55, 0x33]);
        assert_eq!(assets.cells.len(), 720);
        assert_eq!(
            &assets.objects[..15],
            &[2, 2, 8, 2, 2, 1, 5, 8, 8, 1, 2, 1, 1, 3, 0]
        );
        assert_eq!(&assets.objects[85..87], &[4, 4]);
        assert_eq!(assets.objects[85 + 11], 1);
        assert_eq!(assets.objects[167 + 32], 1);
        assert_eq!(assets.objects[167 + 65], 0);
    }

    #[test]
    fn stable_ids_survive_reordering_and_a_full_bank() {
        let mut doc = world();
        doc["version"] = json!(2);
        doc["next_id"] = json!(24);
        let rooms = doc["rooms"].as_array_mut().unwrap();
        for i in 2..24 {
            let mut next = rooms[1].clone();
            next["name"] = json!(format!("Room {i}"));
            rooms.push(next);
        }
        for (i, room) in rooms.iter_mut().enumerate() {
            room["id"] = json!(i);
        }
        rooms.swap(0, 23);
        rooms[23]["objects"][0]["text"] = json!("A|".repeat(126) + "B");
        let assets = compile(doc.to_string().as_bytes()).unwrap();
        assert_eq!(assets.objects[14], 23);
        assert_eq!(assets.objects[14 + 23 * 82], 0);
        assert_eq!(assets.cells.len() + assets.objects.len(), 14835);
        doc["rooms"][0]["id"] = json!(0);
        assert!(compile(doc.to_string().as_bytes()).is_err());
    }

    #[test]
    fn bad_worlds_are_rejected_before_writing() {
        for (path, value) in [
            ("/rooms/0/objects/0/target", json!("Unknown")),
            ("/rooms/0/objects/0/kind", json!("typo")),
            ("/rooms/0/objects/0/give", json!(1)),
            ("/rooms/0/objects/0/text", json!("A||B")),
            ("/rooms/0/objects/0/text", json!("A".repeat(33))),
            ("/rooms/0/objects/0/text", json!("A|".repeat(64) + "B")),
            ("/rooms/0/spawn", json!([5, 8])),
            ("/rooms/1/spawn", json!([255, 8])),
            ("/rooms/1/name", json!("a")),
            ("/rooms/1/rows/0", json!("0".repeat(20))),
            ("/art/0", json!("4".repeat(64))),
            ("/frames", json!(0)),
            ("/ticks", json!(0)),
        ] {
            let mut doc = world();
            *doc.pointer_mut(path).unwrap() = value;
            assert!(compile(doc.to_string().as_bytes()).is_err(), "{path}");
        }
    }
}
