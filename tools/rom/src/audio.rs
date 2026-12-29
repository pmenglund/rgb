//! Bounds-checked Studio audio source to native, bank-relative register streams.
// SPDX-License-Identifier: MIT
pub const STUDIO_AUDIO_VERSION: u8 = 1;
use crate::{
    studio::{fields, list},
    Result,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub struct Compiled {
    pub bytes: Vec<u8>,
    pub report: Value,
}
#[derive(Default)]
struct Bank {
    bytes: Vec<u8>,
    pool: BTreeMap<Vec<u8>, u16>,
    songs: BTreeMap<(Vec<u8>, usize), u16>,
}
impl Bank {
    fn put(&mut self, v: Vec<u8>) -> Result<u16> {
        if let Some(&at) = self.pool.get(&v) {
            return Ok(at);
        }
        let start = self.bytes.len();
        if start + v.len() > 16384 {
            return Err(format!("Audio allocation {} + {} exceeds 16 KiB", start, v.len()).into());
        }
        self.bytes.extend(&v);
        self.pool.insert(v, start as u16);
        Ok(start as u16)
    }
}
fn num(v: &Value, k: &str, max: u64) -> Result<u8> {
    v[k].as_u64()
        .filter(|x| *x <= max)
        .map(|x| x as u8)
        .ok_or_else(|| format!("Expected {k} in 0…{max}").into())
}
fn string<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str()
        .ok_or_else(|| format!("Expected {k} string").into())
}
fn named<'a>(v: &'a Value, ids: &mut BTreeSet<&'a str>) -> Result<&'a str> {
    let id = string(v, "id")?;
    let name = string(v, "name")?;
    if !(1..=64).contains(&id.len())
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        || !ids.insert(id)
        || name.trim().is_empty()
        || name.len() > 80
        || name.chars().any(char::is_control)
    {
        return Err(format!("Invalid or duplicate audio ID or name {id}").into());
    }
    Ok(id)
}
fn pitch(v: &Value) -> Result<i64> {
    v["pitch"]
        .as_i64()
        .filter(|p| (-2..=2047).contains(p))
        .ok_or("Invalid period".into())
}
fn registers(ins: &Value, p: i64, vol: Option<&Value>) -> Result<Vec<u8>> {
    fields(
        ins,
        &[
            "id", "name", "channel", "duty", "volume", "decay", "sweep", "noise", "wave",
        ],
    )?;
    let ch = num(ins, "channel", 3)?;
    let duty = num(ins, "duty", 3)? << 6;
    let mut volume = num(ins, "volume", 15)?;
    if let Some(v) = vol {
        volume = num(v, "volume", 15)?
    }
    let env = volume << 4 | num(ins, "decay", 15)?;
    let sweep = num(ins, "sweep", 127)?;
    let noise = num(ins, "noise", 255)?;
    let wave = list(ins, "wave")?;
    if wave.len() != 32 || wave.iter().any(|s| s.as_u64().is_none_or(|n| n > 15)) {
        return Err("Expected 32 wave samples in 0…15".into());
    }
    let hi = 0x80 | ((p as u16 >> 8) as u8 & 7);
    let mut regs = match ch {
        0 | 1 => vec![sweep, duty, env, p as u8, hi],
        2 => vec![
            128,
            0,
            match volume {
                0 => 0,
                1..=4 => 96,
                5..=8 => 64,
                _ => 32,
            },
            p as u8,
            hi,
        ],
        _ => vec![0, 0, env, noise, 128],
    };
    if ch == 2 {
        for pair in wave.as_chunks::<2>().0 {
            regs.push((pair[0].as_u64().unwrap() * 16 + pair[1].as_u64().unwrap()) as u8)
        }
    }
    Ok(regs)
}

fn sound(bank: &mut Bank, s: &Value) -> Result<(u16, usize, u8)> {
    fields(s, &["id", "name", "priority", "steps"])?;
    let mut data = vec![num(s, "priority", 2)? + 1];
    let steps = list(s, "steps")?;
    if steps.len() > 256 {
        return Err("Limit is 256 steps".into());
    }
    let (mut total, mut mask) = (0, 0);
    for step in steps {
        fields(step, &["ticks", "pitch", "voice"])?;
        let t = num(step, "ticks", 255)?;
        if t == 0 {
            return Err("Step duration must be positive".into());
        }
        let p = pitch(step)?;
        let v = &step["voice"];
        named(v, &mut BTreeSet::new())?;
        let regs = registers(v, p, None)?;
        let ch = if p == -2 { 4 } else { num(v, "channel", 3)? };
        let at = if p < 0 { 0 } else { bank.put(regs)? };
        data.extend([t, ch]);
        data.extend(at.to_le_bytes());
        total += t as usize;
        if ch < 4 {
            mask |= 1 << ch
        }
    }
    data.push(0);
    Ok((if total == 0 { 0 } else { bank.put(data)? }, total, mask))
}

fn song(bank: &mut Bank, s: &Value) -> Result<(u16, usize, u8)> {
    fields(
        s,
        &[
            "id",
            "name",
            "tempo",
            "instruments",
            "patterns",
            "order",
            "loopStart",
        ],
    )?;
    let tempo = num(s, "tempo", 255)?;
    let order = list(s, "order")?;
    let repeat = num(s, "loopStart", 255)? as usize;
    if tempo == 0 || order.len() > 64 || repeat >= order.len() {
        return Err("Expected positive tempo and 1–64 patterns with a valid loop".into());
    }
    if order.len() * 64 * tempo as usize > 65536 {
        return Err("Song exceeds 65,536 ticks. Reduce the tempo divisor or order length.".into());
    }
    let mut ids = BTreeSet::new();
    let mut voices = BTreeMap::new();
    for ins in list(s, "instruments")? {
        registers(ins, 0, None)?;
        voices.insert(named(ins, &mut ids)?, ins);
    }
    let mut patterns = BTreeMap::new();
    for pat in list(s, "patterns")? {
        fields(pat, &["id", "name", "cells"])?;
        let mut rows = BTreeMap::new();
        for c in list(pat, "cells")? {
            let vol = c.get("volume").is_some();
            if vol {
                fields(c, &["row", "channel", "pitch", "instrument", "volume"])?;
            } else {
                fields(c, &["row", "channel", "pitch", "instrument"])?;
            }
            let pos = (num(c, "row", 63)?, num(c, "channel", 3)?);
            let ins = *voices
                .get(string(c, "instrument")?)
                .ok_or("Missing instrument")?;
            if num(ins, "channel", 3)? != pos.1
                || pitch(c)? < -1
                || rows.insert(pos, (c, ins)).is_some()
            {
                return Err("Invalid or overlapping note or instrument channel".into());
            }
            if vol {
                num(c, "volume", 15)?;
            }
        }
        patterns.insert(named(pat, &mut ids)?, rows);
    }
    if patterns.len() > 64 || voices.len() > 64 {
        return Err("Limit is 64 patterns and 64 instruments".into());
    }
    let mut stream = vec![];
    let mut loop_at = 0;
    let mut channels = 0;
    let mut prev = None;
    for (index, key) in order.iter().enumerate() {
        let rows = patterns
            .get(key.as_str().ok_or("Invalid pattern ID")?)
            .ok_or("Missing pattern")?;
        if index == repeat {
            loop_at = stream.len();
            prev = None
        }
        for row in 0..64 {
            let start = stream.len();
            let mut mask = 0;
            stream.extend([tempo, 0]);
            for ch in 0..4 {
                if let Some(&(c, ins)) = rows.get(&(row, ch)) {
                    let p = pitch(c)?;
                    let addr = if p < 0 {
                        0
                    } else {
                        channels |= 1 << ch;
                        bank.put(registers(ins, p, c.get("volume").map(|_| c))?)?
                    };
                    stream.extend(addr.to_le_bytes());
                    mask |= 1 << ch;
                }
            }
            if let Some(i) = prev {
                let last: u8 = stream[i];
                if mask == 0 && last.checked_add(tempo).is_some() {
                    stream[i] = last + tempo;
                    stream.truncate(start);
                    continue;
                }
            }
            prev = Some(start);
            stream[start + 1] = mask;
        }
    }
    if channels == 0 {
        return Ok((0, 0, 0));
    }
    // Compare before relocating the loop word. Its absolute address depends
    // on placement even when the two tracks have identical register streams.
    let key = (stream, loop_at);
    let at = if let Some(&at) = bank.songs.get(&key) {
        at
    } else {
        let mut bytes = key.0.clone();
        bytes.push(0);
        bytes.extend(u16::try_from(bank.bytes.len() + loop_at)?.to_le_bytes());
        let at = bank.put(bytes)?;
        bank.songs.insert(key, at);
        at
    };
    Ok((at, order.len() * 64 * tempo as usize, channels))
}

const OBJECT: &[&str] = &["success", "locked"];
const ROOM: &[&str] = &["enter", "leave"];
const HIT: &[&str] = &["hit"];
fn allowed(kind: &str) -> &'static [&'static str] {
    match kind {
        "enemy" => HIT,
        "player" => &[],
        _ => OBJECT,
    }
}

pub fn compile(
    world: &Value,
    source: &[u8],
    available: usize,
    preview: &[&str],
) -> Result<Compiled> {
    if source.len() > 1048576 {
        return Err("Audio document exceeds 1 MiB".into());
    }
    let a: Value = serde_json::from_slice(source)?;
    fields(&a, &["version", "sounds", "songs", "bindings"])?;
    if a["version"] != 1 || world["version"] != 3 {
        return Err("Expected audio v1 and Objects v3".into());
    }
    let rooms = list(world, "rooms")?;
    if !(1..=24).contains(&rooms.len()) {
        return Err("Invalid room count".into());
    }
    let mut targets = BTreeMap::new();
    let mut defs = BTreeMap::new();
    let mut slots = vec![];
    targets.insert("default".into(), &["success", "locked", "hit"][..]);
    for d in list(world, "definitions")? {
        let id = string(d, "id")?;
        let events = allowed(string(d, "kind")?);
        targets.insert(format!("object:{id}"), events);
        defs.insert(id, events);
    }
    for (ri, r) in rooms.iter().enumerate() {
        let room = format!("room:{}", num(r, "id", 255)?);
        targets.insert(room.clone(), ROOM);
        for (i, e) in ROOM.iter().enumerate() {
            slots.push((ri * 18 + i, vec![room.clone()], *e));
        }
        if list(r, "objects")?.len() > 8 {
            return Err("Too many placements".into());
        }
        for (i, o) in list(r, "objects")?.iter().enumerate() {
            let target = format!("instance:{}", string(o, "id")?);
            let id = string(o, "definition")?;
            let events = *defs.get(id).ok_or("Missing object")?;
            targets.insert(target.clone(), events);
            for (j, e) in events.iter().enumerate() {
                slots.push((
                    ri * 18 + 2 + i * 2 + j,
                    vec!["default".into(), format!("object:{id}"), target.clone()],
                    *e,
                ));
            }
        }
    }
    let mut refs = BTreeSet::new();
    let mut ids = BTreeSet::new();
    let mut assets = BTreeMap::new();
    for (key, is_song) in [("sounds", false), ("songs", true)] {
        for item in list(&a, key)? {
            let id = named(item, &mut ids)?;
            assets.insert(id, (is_song, item));
        }
    }
    let mut links = BTreeMap::new();
    for link in list(&a, "bindings")? {
        let t = string(link, "target")?;
        let e = string(link, "event")?;
        if !targets.get(t).is_some_and(|x| x.contains(&e)) || links.insert((t, e), link).is_some() {
            return Err(format!("Unknown or duplicate event {t} · {e}").into());
        }
        if link
            .as_object()
            .unwrap()
            .keys()
            .any(|k| !matches!(k.as_str(), "target" | "event" | "sound" | "music"))
        {
            return Err("Unsupported audio binding field".into());
        }
        for k in ["sound", "music"] {
            if link.get(k).is_none() {
                continue;
            }
            let v = string(link, k)?;
            let id = if k == "music" {
                if e == "leave" {
                    return Err("Departure accepts only a sound".into());
                }
                let (op, id) = v.split_once(':').unwrap_or((v, ""));
                match op {
                    "continue" | "stop" if op == v => continue,
                    "return" if e != "enter" && op == v => continue,
                    "play" | "restart" => id,
                    "once" if e != "enter" => id,
                    _ => return Err(format!("Invalid music action {v}").into()),
                }
            } else if v.is_empty() {
                continue;
            } else {
                v
            };
            if assets.get(id).map(|x| x.0) != Some(k == "music") {
                return Err(format!("{t} · {e}: missing {k} {id}").into());
            }
            refs.insert(id);
        }
    }
    let mut bank = Bank {
        bytes: vec![0; rooms.len() * 90],
        ..Bank::default()
    };
    let mut report = json!({});
    let mut offsets = BTreeMap::new();
    for (id, (is_song, item)) in assets {
        let bound = refs.contains(id);
        let mut trial = Bank {
            bytes: vec![0],
            ..Bank::default()
        };
        let pack = (preview.is_empty() && bound) || preview.contains(&id);
        let dest = if pack { &mut bank } else { &mut trial };
        let before = dest.bytes.len();
        let (at, ticks, channels) = if is_song {
            song(dest, item)
        } else {
            sound(dest, item)
        }
        .map_err(|e| format!("{}: {e}", item["name"]))?;
        if at == 0 && bound && preview.is_empty() {
            return Err(format!("{} is bound but empty", item["name"]).into());
        }
        let offset = if pack { at } else { 0 };
        if pack && dest.bytes.len() > available {
            return Err(format!(
                "{}: {} bytes needed, {} free in world bank",
                item["name"],
                dest.bytes.len() - before,
                available.saturating_sub(before)
            )
            .into());
        }
        report[id] = json!({"offset":offset,"bytes":dest.bytes.len()-before,"ticks":ticks,"channels":channels});
        offsets.insert(id, offset);
    }
    for (i, path, event) in slots {
        for target in path {
            if let Some(l) = links.get(&(target.as_str(), event)) {
                let b = &mut bank.bytes[i * 5..][..5];
                if let Some(s) = l["sound"].as_str() {
                    b[..2].copy_from_slice(&offsets.get(s).copied().unwrap_or(0).to_le_bytes())
                }
                if let Some(m) = l["music"].as_str() {
                    let (op, id) = m.split_once(':').unwrap_or((m, ""));
                    b[2] = match op {
                        "play" => 1,
                        "restart" => 2,
                        "stop" => 3,
                        "return" => 4,
                        "once" => 5,
                        _ => 0,
                    };
                    b[3..].copy_from_slice(&offsets.get(id).copied().unwrap_or(0).to_le_bytes());
                }
            }
        }
    }
    if bank.bytes.len() > available {
        return Err(format!(
            "Audio needs {} bytes, only {available} free in world bank",
            bank.bytes.len()
        )
        .into());
    }
    Ok(Compiled {
        report: json!({"assets":report,"size":bank.bytes.len(),"free":available-bank.bytes.len()}),
        bytes: bank.bytes,
    })
}
