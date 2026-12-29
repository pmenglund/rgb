//! Resolve linked Studio objects without changing the banked cartridge layout.
// SPDX-License-Identifier: MIT
use crate::{
    studio::{byte, fields, list, script},
    Result,
};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

fn register<'a>(item: &'a Value, ids: &mut HashSet<&'a str>) -> Result<&'a str> {
    let id = item["id"]
        .as_str()
        .filter(|s| {
            (1..=64).contains(&s.len())
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
        })
        .ok_or("invalid permanent ID")?;
    if !ids.insert(id) {
        return Err(format!("duplicate ID {id}").into());
    }
    Ok(id)
}
fn named(item: &Value) -> Result<&str> {
    item["name"]
        .as_str()
        .filter(|s| {
            (1..=80).contains(&s.len())
                && s.trim() == *s
                && !s.chars().any(char::is_control)
                && !s.contains('/')
        })
        .ok_or_else(|| "use a short name without slashes".into())
}
fn check(kind: &str, v: &Value, patrol: bool) -> Result<()> {
    match kind {
        "player" => fields(v, &[]),
        "enemy" => {
            fields(v, &["interval"])?;
            match byte(v, "interval")? {
                16 => Ok(()),
                8 | 32 if patrol => Ok(()),
                _ => Err("use 8, 16 or 32 ticks (converted games require 16)".into()),
            }
        }
        "pickup" | "switch" | "door" | "npc" | "beacon" => {
            fields(v, &["need", "give", "text", "locked"])?;
            let (need, give) = (byte(v, "need")?, byte(v, "give")?);
            if matches!(kind, "pickup" | "switch") && give == 0 {
                return Err("choose a nonempty give mask".into());
            }
            if matches!(kind, "door" | "beacon") && need & give != 0 {
                return Err("need/give cannot require the same lamp on and off".into());
            }
            for key in ["text", "locked"] {
                script(v, key, &mut vec![], 128).map_err(|e| format!("{key}: {e}"))?;
            }
            Ok(())
        }
        _ => Err("unknown behavior".into()),
    }
}

/// The flat representation is ephemeral. Only the linked input may be saved.
pub fn resolve(doc: &Value) -> Result<Value> {
    project(doc, false)
}
/// Ordered rooms and slots form the host identity map. IDs never enter the ROM.
pub fn view(doc: &Value) -> Result<Value> {
    project(doc, true)
}
fn project(doc: &Value, metadata: bool) -> Result<Value> {
    fields(
        doc,
        &[
            "version",
            "rooms",
            "art",
            "frames",
            "ticks",
            "next_id",
            "sheets",
            "sprites",
            "definitions",
            "patrol",
        ],
    )?;
    if doc["version"] != 3 || !(1..=24).contains(&list(doc, "rooms")?.len()) {
        return Err("expected an Objects world with 1–24 rooms".into());
    }
    let patrol = doc["patrol"].as_bool().ok_or("missing patrol capability")?;
    let mut ids = HashSet::new();
    let mut sheets = HashMap::new();
    for s in list(doc, "sheets")? {
        fields(s, &["id", "name", "columns", "rows"])?;
        let id = register(s, &mut ids)?;
        named(s)?;
        let (w, h) = (byte(s, "columns")?, byte(s, "rows")?);
        if !(1..=32).contains(&w) || !(1..=32).contains(&h) {
            return Err(format!("sheet {id}: expected 1–32 rows and columns").into());
        }
        sheets.insert(id, u64::from(w) * u64::from(h));
    }
    let mut sprites = HashMap::new();
    let mut occupied = HashSet::new();
    for s in list(doc, "sprites")? {
        fields(s, &["id", "name", "sheet", "cells", "tile", "role"])?;
        let id = register(s, &mut ids)?;
        let name = named(s)?;
        let capacity = *sheets
            .get(s["sheet"].as_str().unwrap_or(""))
            .ok_or_else(|| format!("{name}: missing sheet"))?;
        let cells = list(s, "cells")?;
        let tile = byte(s, "tile")?;
        let count = cells.len();
        let allowed = match s["role"].as_str() {
            Some("player") => {
                tile == 32 && (1..=4).contains(&count) && usize::from(byte(doc, "frames")?) <= count
            }
            Some("enemy") => tile == 36 && count == 2,
            Some("tiles") => matches!(tile,8..=16|25..=30) && count == 2,
            _ => false,
        };
        if !allowed
            || cells
                .iter()
                .any(|c| c.as_u64().is_none_or(|n| n >= capacity))
            || (0..count).any(|i| !occupied.insert(usize::from(tile) + i))
        {
            return Err(format!(
                "{name}: invalid cells or reserved, incompatible or overlapping tiles"
            )
            .into());
        }
        sprites.insert(id, s);
    }
    let mut definitions = HashMap::new();
    let mut names = HashSet::new();
    let mut players = 0;
    for d in list(doc, "definitions")? {
        fields(d, &["id", "name", "kind", "sprite", "defaults"])?;
        let id = register(d, &mut ids)?;
        let name = named(d)?;
        if !names.insert(name.to_lowercase()) {
            return Err(format!("duplicate object name {name}").into());
        }
        let kind = d["kind"].as_str().ok_or("missing behavior")?;
        let s = sprites
            .get(d["sprite"].as_str().unwrap_or(""))
            .ok_or_else(|| format!("{name}: missing sprite"))?;
        let role = match kind {
            "player" => {
                players += 1;
                "player"
            }
            "enemy" => "enemy",
            _ => "tiles",
        };
        if s["role"] != role {
            return Err(format!("{name}: choose a compatible {role} sprite").into());
        }
        check(kind, &d["defaults"], patrol).map_err(|e| format!("{name} defaults: {e}"))?;
        definitions.insert(id, (d, kind, byte(s, "tile")?));
    }
    if players != 1 {
        return Err("exactly one Player definition is required".into());
    }
    let rooms = list(doc, "rooms")?;
    let mut output = doc.clone();
    let mut pages = 0;
    for (i, r) in rooms.iter().enumerate() {
        fields(r, &["id", "name", "rows", "objects", "spawn"])?;
        if list(r, "objects")?.len() > 8 {
            return Err(format!("{}: all eight slots are occupied", r["name"]).into());
        }
        for (slot, o) in list(r, "objects")?.iter().enumerate() {
            let id = register(o, &mut ids)?;
            let (d, kind, tile) = *definitions
                .get(o["definition"].as_str().unwrap_or(""))
                .ok_or_else(|| format!("{} {id}: missing object", r["name"]))?;
            let label = format!(
                "{} · {} · {id} ({}, {})",
                r["name"], d["name"], o["x"], o["y"]
            );
            let mut keys = vec!["id", "definition", "x", "y", "overrides"];
            if kind == "door" {
                keys.push("destination");
            }
            fields(o, &keys).map_err(|e| format!("{label}: {e}"))?;
            if kind == "player" {
                return Err("move the start instead of placing a second player".into());
            }
            let mut values = d["defaults"].clone();
            for (k, v) in o["overrides"]
                .as_object()
                .ok_or("expected sparse overrides")?
            {
                if values.get(k).is_none() {
                    return Err(format!("{label}: unsupported override {k}").into());
                }
                values[k] = v.clone();
            }
            check(kind, &values, patrol).map_err(|e| format!("{label}: {e}"))?;
            let mut actor = if kind == "enemy" {
                // Offset 4 is unused by the sentry interaction. Zero keeps legacy speed.
                let n = byte(&values, "interval")?;
                json!({"need":if n==16 {0}else{n},"give":0,"text":"","locked":""})
            } else {
                values.clone()
            };
            actor["kind"] = kind.into();
            actor["x"] = o["x"].clone();
            actor["y"] = o["y"].clone();
            actor["tile"] = if kind == "enemy" { 14 } else { tile }.into();
            actor["target"] = if kind == "door" {
                let to = byte(o, "destination")?;
                rooms
                    .iter()
                    .find(|dest| dest["id"] == to)
                    .ok_or_else(|| format!("{label}: choose an existing destination"))?["name"]
                    .clone()
            } else {
                "".into()
            };
            for field in ["text", "locked"] {
                let text = actor[field].as_str().unwrap();
                if !text.is_empty() {
                    pages += text.split('|').count();
                }
                if pages > 128 {
                    return Err(format!("{label}: {field} exceeds 128 expanded pages").into());
                }
            }
            if metadata {
                for k in keys {
                    actor[k] = o[k].clone();
                }
                if kind == "enemy" {
                    actor["interval"] = values["interval"].clone();
                }
            }
            output["rooms"][i]["objects"][slot] = actor;
        }
    }
    if !metadata {
        output["version"] = 2.into();
        for k in ["definitions", "sprites", "sheets", "patrol"] {
            output.as_object_mut().unwrap().remove(k);
        }
    }
    Ok(output)
}
