//! Bounded operations on linked drafts. Every result is compiled before it leaves the helper.
// SPDX-License-Identifier: MIT
use rgb_rom::{objects, studio::compile, Result};
use serde_json::{json, Value};

pub fn sheet(bytes: &[u8]) -> Result<Value> {
    let header = bytes.get(16..24).ok_or("missing PNG dimensions")?;
    let dim = |b: &[u8]| u32::from_be_bytes(b.try_into().unwrap());
    let (w, h) = (dim(&header[..4]), dim(&header[4..]));
    if [w, h].iter().any(|n| !(8..=256).contains(n) || n % 8 != 0) {
        return Err("use a static, opaque PNG aligned to 8×8 cells, up to 256×256".into());
    }
    let rgb = rgb_rom::pixels(bytes, w, h)?;
    let mut cells = vec![String::new(); (w * h / 64) as usize];
    for (pos, p) in rgb.as_chunks::<3>().0.iter().enumerate() {
        let (x, y) = (pos % w as usize, pos / w as usize);
        let luma = (299 * u32::from(p[0]) + 587 * u32::from(p[1]) + 114 * u32::from(p[2])) / 1000;
        cells[y / 8 * (w as usize / 8) + x / 8].push((b'3' - ((luma + 42) / 85) as u8) as char);
    }
    Ok(json!({"columns":w/8,"rows":h/8,"cells":cells}))
}

fn at(list: &Value, id: &Value) -> Result<usize> {
    list.as_array()
        .and_then(|a| a.iter().position(|v| v["id"] == *id))
        .ok_or_else(|| format!("missing selection {id}").into())
}
fn push(list: &mut Value, item: Value) -> Result<()> {
    list.as_array_mut().ok_or("missing collection")?.push(item);
    Ok(())
}
fn remove(list: &mut Value, id: &Value) -> Result<Value> {
    let i = at(list, id)?;
    Ok(list.as_array_mut().unwrap().remove(i))
}
fn placement(doc: &Value, id: &Value) -> Result<(usize, usize)> {
    doc["rooms"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .find_map(|(i, r)| at(&r["objects"], id).ok().map(|j| (i, j)))
        .ok_or_else(|| "placement no longer exists".into())
}

pub fn convert(src: &[u8], mut doc: Value) -> Result<Value> {
    let before = compile(src)?;
    if doc["version"] != 2 {
        return Err("only banked Relay projects can be copied".into());
    }
    doc["version"] = 3.into();
    doc["patrol"] = false.into();
    doc["sheets"] = json!([{"id":"relay","name":"Relay","columns":4,"rows":4}]);
    doc["sprites"] = json!([]);
    let frames = doc["frames"].as_u64().unwrap();
    for (name, role, tile, first, n) in [
        ("Walk", "player", 32, 0, frames),
        ("Sentry", "enemy", 36, 4, 2),
        ("Cell", "tiles", 12, 6, 2),
        ("Door", "tiles", 8, 8, 2),
        ("Switch", "tiles", 10, 10, 2),
        ("Keeper", "tiles", 14, 12, 2),
        ("Beacon", "tiles", 16, 14, 2),
    ] {
        push(
            &mut doc["sprites"],
            json!({"id":name,"name":name,"role":role,"tile":tile,"sheet":"relay","cells":(first..first+n).collect::<Vec<_>>()}),
        )?;
    }
    let mut defs =
        json!([{"id":"player","name":"Player","kind":"player","sprite":"Walk","defaults":{}}]);
    let original = doc["rooms"].clone();
    for (i, r) in original.as_array().unwrap().iter().enumerate() {
        for (j, o) in r["objects"].as_array().unwrap().iter().enumerate() {
            let id = format!("d{i}-{j}");
            let sprite = if o["kind"] == "enemy" {
                "Sentry".into()
            } else {
                doc["sprites"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|s| s["tile"] == o["tile"])
                    .ok_or("unrecognized Relay tile pair")?["id"]
                    .clone()
            };
            let defaults = if o["kind"] == "enemy" {
                json!({"interval":16})
            } else {
                json!({"give":o["give"],"need":o["need"],"text":o["text"],"locked":o["locked"]})
            };
            let name = format!(
                "{} {} {}",
                r["name"].as_str().unwrap(),
                o["kind"].as_str().unwrap(),
                j + 1
            );
            push(
                &mut defs,
                json!({"id":id,"name":name,"kind":o["kind"],"sprite":sprite,"defaults":defaults}),
            )?;
            let mut linked = json!({"id":format!("i{i}-{j}"),"definition":id,"x":o["x"],"y":o["y"],"overrides":{}});
            if o["kind"] == "door" {
                linked["destination"] = original
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|dest| dest["name"] == o["target"])
                    .ok_or("missing room")?["id"]
                    .clone();
            }
            doc["rooms"][i]["objects"][j] = linked;
        }
    }
    doc["definitions"] = defs;
    let after = compile(&serde_json::to_vec(&doc)?)?;
    if (before.tiles, before.cells, before.objects) != (after.tiles, after.cells, after.objects) {
        return Err("conversion would change cartridge assets".into());
    }
    Ok(doc)
}

pub fn edit(doc: &mut Value, req: &Value) -> Result<()> {
    let id = &req["id"];
    let action = req["action"].as_str().ok_or("missing action")?;
    match action {
        "create" => push(&mut doc["definitions"], req["item"].clone())?,
        "duplicate" => {
            let mut item = doc["definitions"][at(&doc["definitions"], id)?].clone();
            item["id"] = req["newID"].clone();
            item["name"] = req["name"].clone();
            push(&mut doc["definitions"], item)?;
        }
        "rename" | "delete" => {
            let key = match req["collection"].as_str() {
                Some(k @ ("rooms" | "sprites" | "sheets" | "definitions")) => k,
                _ => return Err("unknown collection".into()),
            };
            if action == "delete" {
                remove(&mut doc[key], id)?;
            } else {
                let i = at(&doc[key], id)?;
                doc[key][i]["name"] = req["name"].clone();
            }
        }
        "room" => {
            let mut r = if req["copy"].is_null() {
                let dimension = |field: &str, default: usize| -> Result<usize> {
                    let Some(n) = req.get(field) else {
                        return Ok(default);
                    };
                    let size = super::author::index(n, 33)?;
                    if size < 3 {
                        return Err("allow at least two walls and one floor tile".into());
                    }
                    Ok(size)
                };
                let width = dimension("width", 20)?;
                let height = dimension("height", 18)?;
                // Pad smaller axes up to the display size with solid tiles.
                let stride = width.max(20);
                let mut rows = vec!["1".repeat(stride); height.max(18)];
                let floor = format!(
                    "1{}{}",
                    "0".repeat(width - 2),
                    "1".repeat(stride + 1 - width)
                );
                rows[1..height - 1].fill(floor);
                json!({"rows":rows,"spawn":[2.min(width-2),9.min(height-2)],"objects":[]})
            } else {
                let mut r = doc["rooms"][at(&doc["rooms"], &req["copy"])?].clone();
                for (n, o) in r["objects"].as_array_mut().unwrap().iter_mut().enumerate() {
                    o["id"] = format!("{}-{n}", id.as_str().ok_or("missing copy ID")?).into();
                }
                r
            };
            r["id"] = doc["next_id"].clone();
            r["name"] = req["name"].clone();
            doc["next_id"] = (doc["next_id"].as_u64().unwrap() + 1).into();
            push(&mut doc["rooms"], r)?;
        }
        "order" => {
            let r = remove(&mut doc["rooms"], id)?;
            let a = doc["rooms"].as_array_mut().unwrap();
            let pos = super::author::index(&req["index"], a.len() + 1)?;
            a.insert(pos, r);
        }
        "sprite" => {
            let i = at(&doc["definitions"], id)?;
            doc["definitions"][i]["sprite"] = req["sprite"].clone();
        }
        "defaults" | "override" | "reset" | "promote" => {
            for target in req["ids"].as_array().ok_or("choose recipients")? {
                let (i, j, d) = if action == "defaults" {
                    (0, 0, at(&doc["definitions"], target)?)
                } else {
                    let (i, j) = placement(doc, target)?;
                    (
                        i,
                        j,
                        at(
                            &doc["definitions"],
                            &doc["rooms"][i]["objects"][j]["definition"],
                        )?,
                    )
                };
                for (key, v) in req["values"].as_object().ok_or("missing fields")? {
                    if doc["definitions"][d]["defaults"].get(key).is_none() {
                        return Err("field outside this event".into());
                    }
                    if action == "defaults" {
                        doc["definitions"][d]["defaults"][key] = v.clone();
                        continue;
                    }
                    let local = &mut doc["rooms"][i]["objects"][j]["overrides"];
                    if action == "override" {
                        local[key] = v.clone();
                    } else if let Some(old) = local.as_object_mut().unwrap().remove(key) {
                        if action == "promote" {
                            doc["definitions"][d]["defaults"][key] = old;
                        }
                    }
                }
            }
        }
        "unique" | "group" => {
            let (i, j) = placement(doc, id)?;
            let o = &doc["rooms"][i]["objects"][j];
            let mut d = doc["definitions"][at(&doc["definitions"], &o["definition"])?].clone();
            for (k, v) in o["overrides"].as_object().unwrap() {
                d["defaults"][k] = v.clone()
            }
            let mut overrides = json!({});
            if action == "unique" {
                d["id"] = req["newID"].clone();
                d["name"] = req["name"].clone();
                push(&mut doc["definitions"], d)?;
            } else {
                let shared = &doc["definitions"][at(&doc["definitions"], &req["newID"])?];
                if d["kind"] != shared["kind"] || d["sprite"] != shared["sprite"] {
                    return Err("choose the same role and sprite".into());
                }
                for (k, v) in d["defaults"].as_object().unwrap() {
                    if v != &shared["defaults"][k] || o["overrides"].get(k).is_some() {
                        overrides[k] = v.clone();
                    }
                }
            }
            let o = &mut doc["rooms"][i]["objects"][j];
            o["definition"] = req["newID"].clone();
            o["overrides"] = overrides;
        }
        "place" | "start" => {
            let i = at(&doc["rooms"], &req["roomID"])?;
            if action == "start" {
                doc["rooms"][i]["spawn"] = json!([req["x"], req["y"]]);
            } else {
                push(&mut doc["rooms"][i]["objects"], req["item"].clone())?;
            }
        }
        "position" | "destination" | "remove" => {
            let (i, j) = placement(doc, id)?;
            let objects = &mut doc["rooms"][i]["objects"];
            match action {
                "position" => {
                    objects[j]["x"] = req["x"].clone();
                    objects[j]["y"] = req["y"].clone();
                }
                "destination" => objects[j]["destination"] = req["destination"].clone(),
                _ => {
                    remove(objects, id)?;
                }
            }
        }
        "import" => {
            if !req["sheet"].is_null() {
                push(&mut doc["sheets"], req["sheet"].clone())?;
            }
            if let Some(resize) = req.get("resize") {
                let n = at(&doc["sheets"], &resize["id"])?;
                if req["reimport"] != true
                    || doc["sprites"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|s| s["sheet"] == resize["id"])
                        .any(|old| {
                            !req["sprites"].as_array().is_some_and(|list| {
                                list.iter().any(|frame| {
                                    frame["sprite"]["id"] == old["id"]
                                        && frame["sprite"]["sheet"] == old["sheet"]
                                })
                            })
                        })
                {
                    return Err("remap all sprites on the resized sheet".into());
                }
                for k in ["columns", "rows"] {
                    doc["sheets"][n][k] = resize[k].clone();
                }
            }
            let mut updated = std::collections::HashSet::new();
            for frame in req["sprites"].as_array().ok_or("choose sprites")? {
                let s = &frame["sprite"];
                let key = s["id"].as_str().ok_or("choose sprite")?;
                if !updated.insert(key) {
                    return Err("duplicate sprite update".into());
                }
                let tile = super::author::index(&s["tile"], 38)?;
                let art = frame["art"].as_array().ok_or("choose frames")?;
                if !(1..=4).contains(&art.len())
                    || Some(art.len()) != s["cells"].as_array().map(Vec::len)
                {
                    return Err("incorrect frame count".into());
                }
                if let Ok(i) = at(&doc["sprites"], &s["id"]) {
                    if doc["sprites"][i]["tile"] != tile || doc["sprites"][i]["role"] != s["role"] {
                        return Err("cannot relocate reserved frames".into());
                    }
                    doc["sprites"][i] = s.clone();
                } else {
                    for room in doc["rooms"].as_array().unwrap() {
                        for row in room["rows"].as_array().unwrap() {
                            if row
                                .as_str()
                                .unwrap()
                                .chars()
                                .filter_map(|c| c.to_digit(32))
                                .any(|n| (tile..tile + art.len()).contains(&(n as usize)))
                            {
                                return Err("these tiles are in use by terrain".into());
                            }
                        }
                    }
                    push(&mut doc["sprites"], s.clone())?;
                }
                if s["role"] == "player" && req["reimport"] != true {
                    doc["frames"] = art.len().into();
                }
                for (n, pixels) in art.iter().enumerate() {
                    doc["art"][tile + n] = pixels.clone();
                }
            }
            if !req["assign"].is_null() {
                let i = at(&doc["definitions"], &req["assign"])?;
                doc["definitions"][i]["sprite"] = req["sprites"][0]["sprite"]["id"].clone();
            }
        }
        _ => return Err("unknown library action".into()),
    }
    Ok(())
}

pub fn interaction(doc: &mut Value, req: &Value, i: usize, j: usize, value: &Value) -> Result<()> {
    let projected = objects::view(doc)?;
    let actor = &projected["rooms"][i]["objects"][j];
    if actor["kind"] == "enemy" {
        return Err("select an interaction".into());
    }
    if actor["target"] != value["target"] {
        if actor["kind"] != "door" {
            return Err("only doors have destinations".into());
        }
        let dest = doc["rooms"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["name"] == value["target"])
            .ok_or("choose an existing room")?["id"]
            .clone();
        doc["rooms"][i]["objects"][j]["destination"] = dest;
    }
    let local = &mut doc["rooms"][i]["objects"][j];
    if !req["id"].is_null() && local["id"] != req["id"] {
        return Err("stale placement".into());
    }
    for k in ["need", "give", "text", "locked"] {
        if actor[k] != value[k] {
            local["overrides"][k] = value[k].clone()
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const START: &[u8] =
        include_bytes!("../../../examples/pressure-plate-rom/templates/objects/assets/studio.json");
    fn game() -> Value {
        serde_json::from_slice(START).unwrap()
    }
    fn assets(v: &Value) -> Result<rgb_rom::studio::Assets> {
        compile(&serde_json::to_vec(v)?)
    }
    fn linked() -> Value {
        let mut w = game();
        edit(&mut w,&json!({"action":"create","item":{"id":"power","name":"Power Cell","kind":"pickup","sprite":"cell","defaults":{"need":0,"give":1,"text":"POWER CELL","locked":""}}})).unwrap();
        for i in 0..2 {
            edit(&mut w,&json!({"action":"place","roomID":i,"item":{"id":format!("p{i}"),"definition":"power","x":6,"y":9,"overrides":{}}})).unwrap();
        }
        w
    }
    #[test]
    fn equivalent_banked_world_and_conversion() {
        let mut w = linked();
        let mut flat = game();
        for key in ["patrol", "sheets", "sprites", "definitions"] {
            flat.as_object_mut().unwrap().remove(key);
        }
        flat["version"] = 2.into();
        for i in 0..2 {
            let target = if i == 0 { "Intake" } else { "Dock" };
            let r = &mut flat["rooms"][i];
            r["objects"][0] = json!({"kind":"door","x":17,"y":9,"tile":8,"need":0,"give":0,"target":target,"text":"","locked":""});
            if i == 1 {
                r["objects"][1] = json!({"kind":"enemy","x":7,"y":11,"tile":14,"need":0,"give":0,"target":"","text":"","locked":""});
            }
            r["objects"].as_array_mut().unwrap().push(json!({"kind":"pickup","x":6,"y":9,"tile":12,"need":0,"give":1,"target":"","text":"POWER CELL","locked":""}));
        }
        let a = assets(&flat).unwrap();
        for name in ["Power Cell", "New label"] {
            w["definitions"][3]["name"] = name.into();
            let b = assets(&w).unwrap();
            assert_eq!(a.tiles, b.tiles);
            assert_eq!(a.cells, b.cells);
            assert_eq!(a.objects, b.objects);
        }
        let relay = include_bytes!(
            "../../../examples/pressure-plate-rom/templates/relay/assets/studio.json"
        );
        let copy = convert(relay, serde_json::from_slice(relay).unwrap()).unwrap();
        assert_eq!(copy["patrol"], false);
        assert_eq!(
            copy["definitions"].as_array().unwrap().len(),
            1 + copy["rooms"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| r["objects"].as_array().unwrap().len())
                .sum::<usize>()
        );
    }
    #[test]
    fn unused_definitions_overrides_and_capacity() {
        for (path, value) in [
            ("/rooms/0/objects/0/definition", json!("gone")),
            ("/rooms/0/objects/0/id", json!("exit1")),
            ("/rooms/0/objects/0/destination", json!(12)),
            ("/rooms/0/spawn", json!([0, 0])),
            ("/rooms/1/objects/1/x", json!(14)),
            ("/rooms/1/objects/1/overrides", json!({"interval":9})),
            ("/rooms/0/objects/0/overrides", json!({"need":2,"give":2})),
            ("/sprites/2/tile", json!(32)),
            ("/sprites/2/cells", json!([7, 8])),
            ("/definitions/2/defaults/text", json!("NO||PAGE")),
            ("/definitions/2/defaults/text", json!("A".repeat(33))),
            ("/definitions/2/defaults/text", json!("bad")),
            (
                "/definitions/2/defaults/text",
                json!(vec!["A"; 65].join("|")),
            ),
            ("/definitions/1/defaults/interval", json!(24)),
        ] {
            let mut w = game();
            *w.pointer_mut(path).unwrap() = value;
            assert!(assets(&w).is_err(), "{path}");
        }
        let mut w = game();
        w["rooms"][1]["objects"].as_array_mut().unwrap().pop();
        w["definitions"][1]["defaults"]["interval"] = 7.into();
        assert!(assets(&w).is_err());
        let mut w = linked();
        w["next_id"] = 9.into();
        edit(&mut w, &json!({"action":"order","id":0,"index":1})).unwrap();
        let a = assets(&w).unwrap();
        assert_eq!(a.objects[14], 1);
        assert_eq!(a.objects[11], 1);
        for i in 2..24 {
            edit(&mut w, &json!({"action":"room","name":format!("Area {i}")})).unwrap();
        }
        for i in 0..120 {
            edit(&mut w,&json!({"action":"duplicate","id":"power","newID":format!("test{i}"),"name":format!("Cell {i}")})).unwrap();
        }
        assert!(assets(&w).is_ok());
        assert_eq!(w["rooms"][2]["id"], 9);
    }
    fn png(w: u32, h: u32, transparent: bool, animated: bool) -> Vec<u8> {
        let mut buf = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut buf, w, h);
            enc.set_color(png::ColorType::Rgba);
            if animated {
                enc.set_animated(1, 0).unwrap();
            }
            let mut writer = enc.write_header().unwrap();
            let mut rgba = vec![];
            for y in 0..h {
                for x in 0..w {
                    let v = 255 - ((x / 8 + (y / 8) * 2) % 4) as u8 * 85;
                    rgba.extend([v, v, v, if transparent { 127 } else { 255 }]);
                }
            }
            writer.write_image_data(&rgba).unwrap();
        }
        buf
    }
    #[test]
    fn numbered_grid_and_atomic_sheet_edits() {
        for data in [
            vec![0; 64],
            png(8, 9, false, false),
            png(8, 8, true, false),
            png(8, 8, false, true),
            png(264, 8, false, false),
        ] {
            assert!(sheet(&data).is_err());
        }
        assert_eq!(
            sheet(&png(8, 8, false, false)).unwrap()["cells"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        let image = sheet(&png(16, 16, false, false)).unwrap();
        assert_eq!(
            image["cells"],
            json!((0..4).map(|i| i.to_string().repeat(64)).collect::<Vec<_>>())
        );
        let mut w = linked();
        let before = assets(&w).unwrap();
        let mut op = json!({"action":"import","sheet":{"id":"image","name":"Grid","columns":2,"rows":2},
            "sprites":[{"sprite":{"id":"pair","name":"Pair","sheet":"image","role":"tiles","tile":25,"cells":[3,1]},
              "art":[image["cells"][3],image["cells"][1]]}],"assign":"power"});
        for n in [0, 12, 18, 23, 31, 36, 71] {
            let mut bad = op.clone();
            bad["sprites"][0]["sprite"]["tile"] = n.into();
            let mut invalid = w.clone();
            assert!(edit(&mut invalid, &bad)
                .and_then(|_| assets(&invalid))
                .is_err());
        }
        edit(&mut w, &op).unwrap();
        let a = assets(&w).unwrap();
        assert_eq!(a.tiles[25 * 16..26 * 16], [255; 16]);
        assert_eq!(a.tiles[26 * 16..27 * 16], [255, 0].repeat(8));
        assert_eq!(before.tiles[..25 * 16], a.tiles[..25 * 16]);
        assert_eq!(before.tiles[27 * 16..], a.tiles[27 * 16..]);
        let flat = objects::view(&w).unwrap();
        assert_eq!(flat["rooms"][0]["objects"][1]["tile"], 25);
        assert_eq!(flat["rooms"][1]["objects"][2]["tile"], 25);
        op["sheet"] = Value::Null;
        op["sprites"][0]["art"][1] = image["cells"][2].clone();
        edit(&mut w, &op).unwrap();
        assert_eq!(
            assets(&w).unwrap().tiles[26 * 16..27 * 16],
            [0, 255].repeat(8)
        );
        assert_eq!(w["sprites"][7]["cells"], json!([3, 1]));
    }
    #[test]
    fn sized_rooms_compile_with_safe_spawns_and_solid_padding() {
        for (w, h) in [
            (3, 3),
            (4, 18),
            (16, 9),
            (20, 18),
            (32, 32),
            (8, 27),
            (29, 11),
        ] {
            let mut v = game();
            edit(
                &mut v,
                &json!({"action":"room","name":"Garden","width":w,"height":h}),
            )
            .unwrap();
            let compiled = assets(&v).unwrap();
            let room = &v["rooms"][2];
            assert_eq!(room["spawn"], json!([2.min(w - 2), 9.min(h - 2)]));
            let stride = w.max(20);
            assert_eq!(compiled.cells.len(), 720 + stride * h.max(18));
            if w > 20 || h > 18 {
                let record = &compiled.objects[3 + 2 * 82..];
                assert_eq!(u16::from_le_bytes([record[21], record[31]]), 720);
                assert_eq!((record[41], record[51]), (stride as u8, h.max(18) as u8));
            }
            for (i, &tile) in compiled.cells[720..].iter().enumerate() {
                let (x, y) = (i % stride, i / stride);
                assert_eq!(tile, u8::from(x == 0 || y == 0 || x >= w - 1 || y >= h - 1));
            }
            if (w, h) == (20, 18) {
                let mut default = game();
                edit(&mut default, &json!({"action":"room","name":"Garden"})).unwrap();
                assert_eq!(default, v);
            }
        }
        for (w, h) in [(2, 18), (20, 2), (-1, 6), (33, 12), (9, 33)] {
            let mut v = game();
            assert!(edit(
                &mut v,
                &json!({"action":"room","name":"Garden","width":w,"height":h})
            )
            .is_err());
            assert_eq!(v, game());
        }
    }
    #[test]
    fn full_room_starts_and_enemy_layout() {
        let mut w = linked();
        w["rooms"][0]["id"] = 6.into();
        w["next_id"] = 7.into();
        w["rooms"][1]["objects"][0]["destination"] = 6.into();
        for x in 7..=12 {
            edit(&mut w,&json!({"action":"place","roomID":6,"item":{"id":format!("p-{x}"),"definition":"power","x":x,"y":9,"overrides":{}}})).unwrap()
        }
        edit(&mut w, &json!({"action":"start","roomID":6,"x":3,"y":9})).unwrap();
        for speed in [8, 16, 32] {
            w["rooms"][1]["objects"][1]["overrides"]["interval"] = speed.into();
            let a = assets(&w).unwrap();
            assert_eq!(&a.objects[3..5], &[3, 9]);
            assert_eq!(a.objects[14], 6);
            assert_eq!(
                a.objects[82 + 5 + 10 + 4],
                if speed == 16 { 0 } else { speed }
            );
        }
        edit(&mut w,&json!({"action":"place","roomID":6,"item":{"id":"extra","definition":"power","x":13,"y":9,"overrides":{}}})).unwrap();
        assert!(assets(&w).is_err());
    }
    #[test]
    fn inheritance_promotion_and_unique() {
        let mut w = linked();
        for (action, id, text) in [
            ("override", "p1", "POWER CELL"),
            ("defaults", "power", "CELL FOUND"),
            ("override", "p0", "BACKUP CELL"),
        ] {
            edit(
                &mut w,
                &json!({"action":action,"ids":[id],"values":{"text":text}}),
            )
            .unwrap();
        }
        let before = objects::view(&w).unwrap();
        assert_eq!(before["rooms"][1]["objects"][2]["text"], "POWER CELL");
        edit(
            &mut w,
            &json!({"action":"promote","ids":["p0"],"values":{"text":""}}),
        )
        .unwrap();
        assert_eq!(w["definitions"][3]["defaults"]["text"], "BACKUP CELL");
        assert_eq!(w["rooms"][0]["objects"][1]["overrides"], json!({}));
        edit(
            &mut w,
            &json!({"action":"unique","id":"p1","newID":"fresh","name":"Independent"}),
        )
        .unwrap();
        assert_eq!(w["rooms"][1]["objects"][2]["id"], "p1");
        assert_eq!(w["definitions"][4]["defaults"]["text"], "POWER CELL");
        edit(&mut w, &json!({"action":"group","id":"p1","newID":"power"})).unwrap();
        assert_eq!(
            w["rooms"][1]["objects"][2]["overrides"]["text"],
            "POWER CELL"
        );
        edit(
            &mut w,
            &json!({"action":"reset","ids":["p1"],"values":{"text":""}}),
        )
        .unwrap();
        assert_eq!(
            objects::view(&w).unwrap()["rooms"][1]["objects"][2]["text"],
            "BACKUP CELL"
        );
        edit(
            &mut w,
            &json!({"action":"delete","collection":"definitions","id":"power"}),
        )
        .unwrap();
        assert!(assets(&w).is_err());
    }
}
