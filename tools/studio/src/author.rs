//! Data-only operations. No paths, project executables or arbitrary patch protocol.
// SPDX-License-Identifier: MIT
use rgb_rom::{pretty, studio::validate_editor as compile, Result};
use serde_json::{json, Value};
use std::io::{self, Read};

pub(crate) fn index(v: &Value, n: usize) -> Result<usize> {
    v.as_u64()
        .and_then(|i| usize::try_from(i).ok())
        .filter(|&i| i < n)
        .ok_or_else(|| "value outside selection".into())
}

fn paint(s: &mut Value, i: usize, c: u8) -> Result<()> {
    let mut bytes = s.as_str().ok_or("invalid tile row")?.as_bytes().to_vec();
    *bytes.get_mut(i).ok_or("outside tile row")? = c;
    *s = String::from_utf8(bytes)?.into();
    Ok(())
}

fn png_op(req: &Value, bytes: &[u8]) -> Result<Value> {
    let width = match req["width"].as_u64() {
        Some(n @ (8 | 64)) => n as usize,
        _ => return Err("expected an eight-pixel frame or tile strip".into()),
    };
    let mut rgb = rgb_rom::pixels(bytes, width as u32, 8)?;
    let tile = index(&req["frame"], width / 8)?;
    let pos = |i: usize| (i / 8 * width + tile * 8 + i % 8) * 3;
    let mut palette = Vec::new();
    if let Some(points) = req["points"].as_array() {
        for p in points {
            let i = pos(index(&p[0], 64)?);
            let val = 255 - index(&p[1], 4)? as u8 * 85;
            rgb[i..i + 3].fill(val);
        }
    }
    for i in 0..64 {
        let start = pos(i);
        let y = (299 * u32::from(rgb[start])
            + 587 * u32::from(rgb[start + 1])
            + 114 * u32::from(rgb[start + 2]))
            / 1000;
        palette.push(3 - (y + 42) / 85);
    }
    let bytes = encode_rgb(width as u32, 8, &rgb)?;
    Ok(json!({"version":1,"bytes":bytes,"pixels":palette}))
}

fn encode_rgb(width: u32, height: u32, rgb: &[u8]) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut enc = png::Encoder::new(&mut bytes, width, height);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header()?;
    writer.write_image_data(rgb)?;
    writer.finish()?;
    Ok(bytes)
}

fn operation(req: &Value) -> Result<Value> {
    if req["version"] != 1 {
        return Err("unknown editor protocol".into());
    }
    let bytes: Vec<u8> = serde_json::from_value(req["bytes"].clone())?;
    if bytes.len() > 131072 {
        return Err("asset too large".into());
    }
    let op = req["op"].as_str().ok_or("missing operation")?;
    if op == "sheet" {
        return response(&super::library::sheet(&bytes)?, false);
    }
    if op == "export_frame" {
        let dimension = |key: &str| -> Result<u32> {
            Ok(req
                .get(key)
                .map(|n| serde_json::from_value(n.clone()))
                .transpose()?
                .unwrap_or(8))
        };
        let (w, h) = (dimension("width")?, dimension("height")?);
        if !(8..=80).contains(&w)
            || !(8..=144).contains(&h)
            || w % 8 != 0
            || h % 8 != 0
            || w * h > 40 * 64
            || bytes.len() != (w * h) as usize
            || bytes.iter().any(|&shade| shade > 3)
        {
            return Err("expected one valid frame in shades 0 through 3".into());
        }
        let rgb: Vec<_> = bytes
            .iter()
            .flat_map(|shade| [255 - shade * 85; 3])
            .collect();
        return Ok(json!({"version":1,"bytes":encode_rgb(w, h, &rgb)?}));
    }
    if op == "png" {
        return png_op(req, &bytes);
    }
    let mut doc: Value = serde_json::from_slice(&bytes)?;
    if op == "convert" {
        return response(&super::library::convert(&bytes, doc)?, true);
    }
    let linked = doc["version"] == 3;
    let relay = doc.get("rooms").is_some();
    if linked {
        compile(&bytes)?;
        if op == "resolve" {
            return response(&rgb_rom::objects::view(&doc)?, false);
        }
        if op == "library" {
            super::library::edit(&mut doc, req)?;
            return response(&doc, true);
        }
        if matches!(op, "place" | "remove") {
            return Err("use a permanent placement ID".into());
        }
    }
    let resolved = if linked && op == "move" {
        Some(rgb_rom::objects::view(&doc)?)
    } else {
        None
    };
    let room = if relay {
        compile(&bytes)?;
        index(&req["room"], doc["rooms"].as_array().unwrap().len())?
    } else {
        0
    };
    let part = if relay {
        &mut doc["rooms"][room]
    } else {
        &mut doc
    };
    let (width, height) = if linked {
        // compile above validated the rectangular grid and both axis limits.
        (
            part["rows"][0].as_str().unwrap().len(),
            part["rows"].as_array().unwrap().len(),
        )
    } else {
        (20, 18)
    };
    match op {
        "interaction" if relay => {
            let slot = index(&req["slot"], part["objects"].as_array().unwrap().len())?;
            let obj = &mut part["objects"][slot];
            if obj["kind"] == "enemy" {
                return Err("sentries use the patrol rule".into());
            }
            // Keep room, slot and object identity outside of the proposed replacement.
            let value: Value =
                serde_json::from_str(req["fields"].as_str().ok_or("missing fields")?)?;
            let fields = value.as_object().ok_or("expected interaction fields")?;
            let keys = ["need", "give", "target", "text", "locked"];
            if fields.len() != keys.len() || keys.iter().any(|k| !fields.contains_key(*k)) {
                return Err("only need, give, target, text and locked can be edited".into());
            }
            if linked {
                super::library::interaction(&mut doc, req, room, slot, &value)?;
                return response(&doc, true);
            }
            for key in keys {
                obj[key] = value[key].clone();
            }
        }
        "move" if relay => {
            let slot = index(&req["slot"], part["objects"].as_array().unwrap().len())?;
            let x = index(&req["x"], width)?;
            let obj = &part["objects"][slot];
            if resolved
                .as_ref()
                .map_or(&obj["kind"], |v| &v["rooms"][room]["objects"][slot]["kind"])
                != "enemy"
            {
                return Err("select a sentry".into());
            }
            let y = index(&obj["y"], height)?;
            for col in x..=x + 2 {
                let t = part["rows"][y].as_str().unwrap().as_bytes().get(col);
                if matches!(t, None | Some(b'1' | b'7')) {
                    return Err(format!("Patrol blocked by the wall at ({col}, {y}).").into());
                }
            }
            part["objects"][slot]["x"] = x.into();
        }
        "terrain" => {
            for point in req["points"].as_array().ok_or("missing stroke")? {
                let i = index(&point[0], width * height)?;
                let id = index(&point[1], if relay { 32 } else { 8 })?;
                if !relay
                    && (id == 2
                        || ((i % 20 == 0 || i % 20 == 19 || i / 20 == 0 || i / 20 == 17)
                            && !matches!(id, 1 | 7)))
                {
                    return Err("Keep a closed border and reserve tile 2 for the player.".into());
                }
                let rows = part["rows"].as_array_mut().ok_or("missing terrain")?;
                paint(
                    rows.get_mut(i / width).ok_or("invalid row")?,
                    i % width,
                    b"0123456789abcdefghijklmnopqrstuv"[id],
                )?;
            }
        }
        "art" if relay => {
            let tile = index(&req["frame"], 72)?;
            for p in req["points"].as_array().ok_or("missing pixels")? {
                paint(
                    &mut doc["art"][tile],
                    index(&p[0], 64)?,
                    b'0' + index(&p[1], 4)? as u8,
                )?;
            }
        }
        "timing" if relay => {
            doc["ticks"] = req["ticks"].clone();
            doc["frames"] = req["frames"].clone();
        }
        "place" if relay => {
            let list = part["objects"].as_array_mut().unwrap();
            list.push(req["object"].clone());
        }
        "remove" if relay => {
            let list = part["objects"].as_array_mut().unwrap();
            let i = index(&req["slot"], list.len())?;
            list.remove(i);
        }
        _ => return Err("unsupported edit for this template".into()),
    }
    if linked {
        return response(&doc, true);
    }
    let result = pretty(&doc)?.into_bytes();
    if relay {
        compile(&result)?;
    }
    Ok(json!({"version":1,"bytes":result}))
}

fn response(doc: &Value, authored: bool) -> Result<Value> {
    let mut bytes = serde_json::to_vec(doc)?;
    if authored {
        compile(&bytes)?;
        let formatted = pretty(doc)?.into_bytes();
        if formatted.len() <= 131072 {
            bytes = formatted;
        }
    }
    if bytes.len() > 250_000 {
        return Err("resolved view too large".into());
    }
    Ok(json!({"version":1,"bytes":bytes}))
}

pub fn run() -> Result<()> {
    let mut input = Vec::new();
    io::stdin().take(1_048_577).read_to_end(&mut input)?;
    if input.len() > 1_048_576 {
        return Err("request too large".into());
    }
    let response = operation(&serde_json::from_slice(&input)?)
        .unwrap_or_else(|e| json!({"version":1,"error":e.to_string()}));
    println!("{response}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_column_and_wall() {
        let src = include_bytes!(
            "../../../examples/pressure-plate-rom/templates/relay/assets/studio.json"
        );
        let mut req =
            json!({"version":1,"op":"move","room":1,"slot":4,"x":8,"bytes":src.as_slice()});
        let out = operation(&req).unwrap();
        let data: Vec<u8> = serde_json::from_value(out["bytes"].clone()).unwrap();
        let mut expected: Value = serde_json::from_slice(src).unwrap();
        expected["rooms"][1]["objects"][4]["x"] = 8.into();
        assert_eq!(serde_json::from_slice::<Value>(&data).unwrap(), expected);
        req["x"] = 14.into();
        assert!(operation(&req)
            .unwrap_err()
            .to_string()
            .contains("(16, 11)"));
    }
    #[test]
    fn one_interaction_uses_the_world_compiler() {
        let src = include_bytes!(
            "../../../examples/pressure-plate-rom/templates/relay/assets/studio.json"
        );
        let mut request =
            json!({"version":1,"op":"interaction","room":8,"slot":6,"bytes":src.as_slice()});
        let mut fields = json!({"need":1,"give":32,"text":"READY|GO","locked":"WAIT","target":""});
        request["fields"] = fields.to_string().into();
        let result = operation(&request).unwrap();
        let bytes: Vec<u8> = serde_json::from_value(result["bytes"].clone()).unwrap();
        let mut expected: Value = serde_json::from_slice(src).unwrap();
        for (key, v) in fields.as_object().unwrap() {
            expected["rooms"][8]["objects"][6][key] = v.clone();
        }
        assert_eq!(serde_json::from_slice::<Value>(&bytes).unwrap(), expected);
        for (key, bad) in [
            ("x", json!(1)),
            ("text", json!("A||B")),
            ("locked", json!("lowercase")),
            ("target", json!("Dock")),
            ("need", json!(256)),
            ("give", json!(-1)),
        ] {
            let mut invalid = fields.clone();
            invalid[key] = bad;
            request["fields"] = invalid.to_string().into();
            assert!(operation(&request).is_err(), "{key}");
        }
        request["slot"] = 7.into();
        fields["target"] = "Crowm".into();
        request["fields"] = fields.to_string().into();
        assert!(operation(&request)
            .unwrap_err()
            .to_string()
            .contains("Lens object 8 (door): target"));
        fields["target"] = "Crown".into();
        fields["need"] = 32.into();
        request["fields"] = fields.to_string().into();
        assert!(operation(&request)
            .unwrap_err()
            .to_string()
            .contains("both on and off"));
        request["slot"] = 4.into();
        assert!(operation(&request)
            .unwrap_err()
            .to_string()
            .contains("patrol"));
    }
    #[test]
    fn export_rectangular_pose() {
        let mut req =
            json!({"version":1,"op":"export_frame","width":16,"height":24,"bytes":vec![2;384]});
        let out = operation(&req).unwrap();
        let png: Vec<u8> = serde_json::from_value(out["bytes"].clone()).unwrap();
        assert_eq!(rgb_rom::pixels(&png, 16, 24).unwrap(), vec![85; 384 * 3]);
        for w in [0, 8, 17, 88, u32::MAX] {
            req["width"] = w.into();
            assert!(operation(&req).is_err());
        }
    }
    #[test]
    fn bounded_pixels() {
        let png = include_bytes!("../../../examples/pressure-plate-rom/templates/player.png");
        let mut request = json!({"version":1,"op":"png","width":8,"frame":0,"bytes":png.as_slice(),"points":[[27,1]]});
        let out = operation(&request).unwrap();
        let bytes: Vec<u8> = serde_json::from_value(out["bytes"].clone()).unwrap();
        let mut expected = rgb_rom::pixels(png, 8, 8).unwrap();
        expected[81..84].fill(170);
        assert_eq!(rgb_rom::pixels(&bytes, 8, 8).unwrap(), expected);
        request["points"] = json!([[27, 2], [64, 2]]);
        assert!(operation(&request).is_err());
    }
}
