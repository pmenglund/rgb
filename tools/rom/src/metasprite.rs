//! Single-source sprite artwork. Author complete row-major frames and pack both facings.
// SPDX-License-Identifier: MIT
use crate::Result;
use serde_json::Value;

// World starters reserve 32 background tiles and the original eight sprite tiles.
pub const FIRST_TILE: u8 = 40;

pub fn descriptor(doc: &Value) -> Result<[u8; 9]> {
    if !doc.as_object().is_some_and(|m| {
        m.len() == 5
            && ["width", "height", "ticks", "hitbox", "frames"]
                .iter()
                .all(|k| m.contains_key(*k))
    }) {
        return Err("expected width, height, ticks, hitbox and frames in metasprite.json".into());
    }
    let byte = |k: &str| {
        doc[k]
            .as_u64()
            .and_then(|n| u8::try_from(n).ok())
            .filter(|&n| n > 0)
            .ok_or_else(|| format!("expected {k} in 1..255"))
    };
    let (w, h, ticks) = (byte("width")?, byte("height")?, byte("ticks")?);
    if w % 8 != 0 || h % 8 != 0 || h > 144 {
        return Err("use multiples of 8 pixels, up to 144 pixels tall".into());
    }
    let count = usize::from(w / 8) * usize::from(h / 8);
    if w > 80 || count > 40 {
        return Err(format!(
            "metasprite needs {count} sprites and {} per scanline, limits are 40 and 10",
            w / 8
        )
        .into());
    }
    let [x, y, bw, bh]: [u8; 4] = serde_json::from_value(doc["hitbox"].clone())?;
    if bw == 0 || bh == 0 || x.saturating_add(bw) > w || y.saturating_add(bh) > h {
        return Err("hitbox must fit inside the frame and have positive dimensions".into());
    }
    let frames = doc["frames"].as_array().ok_or("expected frames array")?;
    let max = (256 - usize::from(FIRST_TILE)) / (2 * count);
    if frames.is_empty() || frames.len() > max {
        return Err(format!(
            "use 1..{max} frames to fit both directions in the remaining 216 tiles"
        )
        .into());
    }
    for (i, f) in frames.iter().enumerate() {
        if !f.as_str().is_some_and(|s| {
            s.len() == usize::from(w) * usize::from(h)
                && s.bytes().all(|c| matches!(c, b'0'..=b'3'))
        }) {
            return Err(format!("frame {i} needs {w}×{h} pixels in shades 0 through 3").into());
        }
    }
    Ok([FIRST_TILE, w, h, frames.len() as u8, ticks, x, y, bw, bh])
}

pub fn compile(doc: &Value) -> Result<([u8; 9], Vec<u8>)> {
    let header = descriptor(doc)?;
    let (w, h) = (usize::from(header[1]), usize::from(header[2]));
    let mut tiles = Vec::new();
    for frame in doc["frames"].as_array().unwrap() {
        let pixels = frame.as_str().unwrap().as_bytes();
        for flip in [false, true] {
            for row in (0..h).step_by(8) {
                for col in (0..w).step_by(8) {
                    for y in row..row + 8 {
                        let mut pair = [0u8; 2];
                        for x in col..col + 8 {
                            let c = pixels[y * w + if flip { w - 1 - x } else { x }] - b'0';
                            pair[0] = pair[0] << 1 | (c & 1);
                            pair[1] = pair[1] << 1 | (c >> 1);
                        }
                        tiles.extend(pair);
                    }
                }
            }
        }
    }
    Ok((header, tiles))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn flip_whole_non_square_frames_and_preserve_order() {
        let doc = json!({"width":16,"height":8,"ticks":7,"hitbox":[3,2,8,5],"frames":["1000000000000020".repeat(8),"3".repeat(128)]});
        let (d, tiles) = compile(&doc).unwrap();
        assert_eq!(d, [40, 16, 8, 2, 7, 3, 2, 8, 5]);
        for (i, row) in [[128, 0], [0, 2], [0, 64], [1, 0]].iter().enumerate() {
            assert_eq!(tiles[i * 16..(i + 1) * 16], row.repeat(8));
        }
        assert_eq!(tiles[64..], [255; 64]);
    }
    #[test]
    fn reject_invalid_sizes_pixels_and_budgets() {
        let valid =
            json!({"width":16,"height":16,"ticks":8,"hitbox":[4,4,8,8],"frames":["0".repeat(256)]});
        for (k, v) in [
            ("width", json!(15)),
            ("height", json!(0)),
            ("ticks", json!(0)),
            ("hitbox", json!([1, 1, 16, 8])),
            ("width", json!(88)),
            ("frames", json!([])),
            ("frames", json!(["4".repeat(256)])),
            ("frames", json!(vec!["0".repeat(256); 28])),
        ] {
            let mut bad = valid.clone();
            bad[k] = v;
            assert!(compile(&bad).is_err());
        }
    }
}
