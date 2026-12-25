//! Translate the editable starter art into the two byte arrays consumed on SM83.
use rgb_rom::{replace, Result};
use std::{fs, io::Cursor, path::Path};

fn image(data: &[u8], width: u32) -> Result<Vec<u8>> {
    let mut decoder = png::Decoder::new(Cursor::new(data));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    decoder.set_limits(png::Limits { bytes: 1024 * 1024 });
    let mut reader = decoder.read_info()?;
    if reader.info().size() != (width, 8) || reader.info().animation_control.is_some() {
        return Err(format!("expected a static {width}x8 PNG").into());
    }
    let mut pixels = vec![0; (width * 8 * 4) as usize];
    let frame = reader.next_frame(&mut pixels)?;
    reader.finish()?;
    let channels = frame.color_type.samples();
    let mut tiles = vec![0u8; width as usize * 2];
    for (i, pixel) in pixels[..frame.buffer_size()]
        .chunks_exact(channels)
        .enumerate()
    {
        let luma = match pixel {
            [gray] | [gray, 255] => u32::from(*gray),
            [r, g, b] | [r, g, b, 255] => {
                (299 * u32::from(*r) + 587 * u32::from(*g) + 114 * u32::from(*b)) / 1000
            }
            _ => return Err("use opaque pixels".into()),
        };
        let color = 3 - ((luma + 42) / 85) as u8;
        let x = i % width as usize;
        let row = x / 8 * 16 + i / width as usize * 2;
        tiles[row] |= (color & 1) << (7 - x % 8);
        tiles[row + 1] |= (color >> 1) << (7 - x % 8);
    }
    Ok(tiles)
}

fn terrain(data: &[u8]) -> Result<Vec<u8>> {
    let room: serde_json::Value = serde_json::from_slice(data)?;
    let rows = room
        .as_object()
        .filter(|obj| obj.len() == 1)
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
            if !matches!(id, b'0' | b'1' | b'3'..=b'7') {
                return Err(format!("invalid tile at ({x}, {y}), use 0, 1 or 3 through 7").into());
            }
            if (x == 0 || x == 19 || y == 0 || y == 17) && !matches!(id, b'1' | b'7') {
                return Err(format!("open border at ({x}, {y}), use wall 1 or pillar 7").into());
            }
            cells.push(id - b'0');
        }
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
    let mut tiles = load("tiles.png", 64)?;
    tiles[32..48].copy_from_slice(&load("player.png", 8)?);
    let map = dir.join("rooms/start.json");
    let cells = read(&map)
        .and_then(|data| terrain(&data))
        .map_err(|e| format!("{}: {e}", map.display()))?;
    for (name, bytes) in [("tiles.bin", tiles), ("cells.bin", cells)] {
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
            assert!(terrain(serde_json::json!({"rows":rows}).to_string().as_bytes()).is_err());
        }
    }
}
