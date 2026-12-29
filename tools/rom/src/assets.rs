//! Translate the editable starter art into the byte arrays consumed on SM83.
use rgb_rom::{pixels, replace, Result};
use std::{fs, path::Path};

pub fn screenshot(path: &Path) -> Result<Vec<u8>> {
    pixels(&read(path)?, 160, 144)
}

fn image(data: &[u8], width: u32) -> Result<Vec<u8>> {
    let mut tiles = vec![0u8; width as usize * 2];
    for (i, pixel) in pixels(data, width, 8)?
        .as_chunks::<3>()
        .0
        .iter()
        .enumerate()
    {
        let luma =
            (299 * u32::from(pixel[0]) + 587 * u32::from(pixel[1]) + 114 * u32::from(pixel[2]))
                / 1000;
        let color = 3 - ((luma + 42) / 85) as u8;
        let x = i % width as usize;
        let row = x / 8 * 16 + i / width as usize * 2;
        tiles[row] |= (color & 1) << (7 - x % 8);
        tiles[row + 1] |= (color >> 1) << (7 - x % 8);
    }
    Ok(tiles)
}

fn terrain(data: &[u8], world: bool, roles: &[String], objects: &mut Vec<u8>) -> Result<Vec<u8>> {
    let room: serde_json::Value = serde_json::from_slice(data)?;
    let rows = room
        .as_object()
        .filter(|obj| obj.len() == 1 || (world && obj.len() == 2 && obj.contains_key("objects")))
        .and_then(|obj| obj.get("rows"))
        .and_then(|rows| rows.as_array())
        .filter(|rows| rows.len() == 18)
        .ok_or("expected a single rows array with 18 strings")?;
    let mut cells = Vec::with_capacity(360);
    for (y, row) in rows.iter().enumerate() {
        let line = row
            .as_str()
            .filter(|s| s.len() == 20)
            .ok_or_else(|| format!("row {y} must have 20 tiles"))?;
        for (x, id) in line.bytes().enumerate() {
            let tile = if world {
                (id as char)
                    .to_digit(32)
                    .ok_or_else(|| format!("invalid tile at ({x}, {y}), use 0..9 or a..v"))?
                    as u8
            } else if matches!(id, b'0' | b'1' | b'3'..=b'7') {
                id - b'0'
            } else {
                return Err(format!("invalid tile at ({x}, {y}), use 0, 1 or 3 through 7").into());
            };
            if (x == 0 || x == 19 || y == 0 || y == 17) && !matches!(id, b'1' | b'7') {
                return Err(format!("open border at ({x}, {y}), use wall 1 or pillar 7").into());
            }
            cells.push(tile);
        }
    }
    if let Some(value) = room.get("objects") {
        let entries = value.as_object().ok_or("expected named objects")?;
        let mut positions = std::collections::HashSet::new();
        if entries.len() != roles.len() || roles.iter().any(|role| !entries.contains_key(role)) {
            return Err("object names must match world.json".into());
        }
        for name in roles {
            let [x, y]: [u8; 2] = serde_json::from_value(entries[name].clone())?;
            let clear = |x: u8, y: u8| {
                x < 20 && y < 18 && !matches!(cells[y as usize * 20 + x as usize], 1 | 7)
            };
            if !clear(x, y)
                || !positions.insert((x, y))
                || (name == "bat" && y > 8)
                || (name == "chest" && !clear(x + 1, y))
                || (x, y) == (17, 1)
                || (y == 9
                    && matches!(
                        (name.as_str(), x),
                        ("hero", 1 | 18) | ("key", 18) | ("chest", 1)
                    ))
            {
                return Err(format!("invalid or occupied {name} position ({x}, {y})").into());
            }
            objects.extend([x, y]);
        }
    } else if !roles.is_empty() {
        return Err("missing objects from world.json".into());
    }
    Ok(cells)
}

fn read(path: &Path) -> Result<Vec<u8>> {
    let meta = path.symlink_metadata()?;
    if !meta.is_file() || meta.len() > 1024 * 1024 {
        return Err("expected a regular file up to 1 MiB".into());
    }
    Ok(fs::read(path)?)
}

pub fn compile(dir: &Path) -> Result<()> {
    let load = |name: &str, width| -> Result<Vec<u8>> {
        let path = dir.join(name);
        read(&path)
            .and_then(|data| image(&data, width))
            .map_err(|e| format!("{}: {e}", path.display()).into())
    };
    let manifest = dir.join("world.json");
    let world = manifest.try_exists()?;
    let source = dir.join("studio.json");
    if source.try_exists()? {
        if world {
            return Err("both studio.json and world.json present".into());
        }
        let data = read(&source)?;
        if data.len() > 131072 {
            return Err("studio document too large".into());
        }
        let result = rgb_rom::studio::compile(&data)?;
        let audio = dir.join("audio.json");
        if audio.try_exists()?
            || dir
                .with_file_name("src")
                .join("soundtrack.rs")
                .try_exists()?
        {
            let document = read(&audio).map_err(|e| format!("assets/audio.json: {e}"))?;
            let available = 16384 - result.cells.len() - result.objects.len();
            let output = rgb_rom::audio::compile(
                &serde_json::from_slice(&data)?,
                &document,
                available,
                &[],
            )?;
            let out = dir.join("audio.bin");
            if read(&out).ok().as_ref() != Some(&output.bytes) {
                replace(&out, &output.bytes)?;
            }
        }
        return publish(dir, result.tiles, result.cells, result.objects);
    }
    let (mut tiles, rooms) = if world {
        let entries: Vec<serde_json::Value> = serde_json::from_slice(&read(&manifest)?)?;
        let mut names = Vec::new();
        for entry in entries {
            let (name, roles) = if let Some(name) = entry.as_str() {
                (name.to_owned(), Vec::new())
            } else {
                let mut fields: Vec<String> = serde_json::from_value(entry)?;
                if fields.is_empty() {
                    return Err("expected a room name before object names".into());
                }
                (fields.remove(0), fields)
            };
            names.push((name, roles));
        }
        if !(1..=32).contains(&names.len()) {
            return Err("world.json needs 1..32 room names".into());
        }
        let mut seen = std::collections::HashSet::new();
        for (name, roles) in &names {
            let mut unique = std::collections::HashSet::new();
            if roles.len() > 360
                || roles.iter().any(|role| {
                    role.len() > 32
                        || !role.starts_with(|c: char| c.is_ascii_lowercase())
                        || !role
                            .bytes()
                            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
                        || !unique.insert(role)
                })
            {
                return Err(format!("invalid or duplicate object names for room {name}").into());
            }
            if name.is_empty()
                || name.len() > 64
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                || !seen.insert(name.to_ascii_lowercase())
            {
                return Err(format!("invalid or duplicate room name: {name}").into());
            }
        }
        // A generated adventure pins its room and object ABI separately
        // from the order in which the author browses rooms.
        let layout = dir.join("save-layout.json");
        if layout.try_exists()? {
            let saved: Vec<Vec<String>> = serde_json::from_slice(&read(&layout)?)?;
            let mut ordered = Vec::new();
            for record in saved {
                let (room, roles) = record.split_first().ok_or("missing stable room name")?;
                let index = names
                    .iter()
                    .position(|(n, _)| n == room)
                    .ok_or("room change would invalidate saves, migrate save-layout.json first")?;
                let (_, current) = names.remove(index);
                if current.len() != roles.len() || !current.iter().all(|r| roles.contains(r)) {
                    return Err("object changes require updating save-layout.json".into());
                }
                ordered.push((room.clone(), roles.to_vec()));
            }
            if !names.is_empty() {
                return Err("new rooms require updating save-layout.json".into());
            }
            names = ordered;
        }
        (load("tiles.png", 256)?, names)
    } else {
        (
            load("tiles.png", 64)?,
            vec![("start".to_owned(), Vec::new())],
        )
    };
    if world {
        tiles.extend(load("sprites.png", 64)?);
    } else {
        tiles[32..48].copy_from_slice(&load("player.png", 8)?);
    }
    let mut cells = Vec::new();
    let mut objects = Vec::new();
    for (room, roles) in rooms {
        let map = dir.join("rooms").join(format!("{room}.json"));
        cells.extend(
            read(&map)
                .and_then(|data| terrain(&data, world, &roles, &mut objects))
                .map_err(|e| format!("{}: {e}", map.display()))?,
        );
    }
    // Preserve existing object offsets. World games may opt into an extra
    // nine-byte actor descriptor after their room placements.
    let actor = dir.join("metasprite.json");
    if world && actor.try_exists()? {
        let doc = serde_json::from_slice(&read(&actor)?)?;
        let (descriptor, art) =
            rgb_rom::metasprite::compile(&doc).map_err(|e| format!("{}: {e}", actor.display()))?;
        debug_assert_eq!(tiles.len(), usize::from(descriptor[0]) * 16);
        objects.extend(descriptor);
        tiles.extend(art);
    }
    publish(dir, tiles, cells, objects)
}

fn publish(dir: &Path, tiles: Vec<u8>, cells: Vec<u8>, objects: Vec<u8>) -> Result<()> {
    for (name, bytes) in [
        ("tiles.bin", tiles),
        ("cells.bin", cells),
        ("objects.bin", objects),
    ] {
        let path = dir.join(name);
        if read(&path).ok().as_ref() != Some(&bytes) {
            replace(&path, &bytes)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quantizes_rgb_into_dmg_bitplanes() -> Result<()> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, 8, 8);
        encoder.set_color(png::ColorType::Rgb);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&[255, 255, 255, 170, 170, 170, 85, 85, 85, 0, 0, 0].repeat(16))?;
        writer.finish()?;
        assert_eq!(image(&bytes, 8)?, [0x55, 0x33].repeat(8));
        assert!(image(&bytes, 64).is_err());
        assert!(image(&bytes[..bytes.len() - 5], 8).is_err());
        Ok(())
    }
    #[test]
    fn reject_broken_maps() {
        for row in [
            "1",
            "01111111111111111111",
            "11111111121111111111",
            "11111111181111111111",
        ] {
            let mut rows = vec!["11111111111111111111"; 18];
            rows[1] = row;
            assert!(terrain(
                serde_json::json!({"rows":rows}).to_string().as_bytes(),
                false,
                &[],
                &mut Vec::new()
            )
            .is_err());
        }
    }
}
