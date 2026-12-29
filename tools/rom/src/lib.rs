//! Host-side cartridge and inspection formats shared with standalone starters.
pub mod audio;
pub mod metasprite;
pub mod objects;
pub mod studio;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, fs, io::Write, path::Path, process::Command};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub fn run(command: &mut Command) -> Result<String> {
    let output = command.output()?;
    if !output.status.success() {
        return Err(format!("{command:?}: {}", String::from_utf8_lossy(&output.stderr)).into());
    }
    Ok(String::from_utf8(output.stdout)?)
}

pub fn digest(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(64);
    for b in Sha256::digest(bytes) {
        write!(out, "{b:02x}").unwrap();
    }
    out
}

pub fn pretty(value: &Value) -> Result<String> {
    Ok(serde_json::to_string_pretty(value)? + "\n")
}

pub fn replace(path: &Path, data: &[u8]) -> Result<()> {
    let temp = path.with_extension(format!("tmp-{}", std::process::id()));
    let mut file = fs::File::create_new(&temp)?;
    let result = file.write_all(data).and_then(|_| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    Ok(result?)
}

pub fn header_sum(data: &[u8]) -> u8 {
    data[0x134..0x14d]
        .iter()
        .fold(0u8, |sum, byte| sum.wrapping_sub(*byte).wrapping_sub(1))
}

pub fn global_sum(data: &[u8]) -> [u8; 2] {
    data[..0x14e]
        .iter()
        .chain(&data[0x150..])
        .fold(0u16, |sum, &byte| sum.wrapping_add(byte as u16))
        .to_be_bytes()
}

fn symbol(listing: &str, name: &str, kinds: &[&str]) -> Result<(usize, usize)> {
    let mut entries = listing.lines().filter_map(|line| {
        let mut words = line.split_whitespace();
        let addr = words.next()?;
        let size = words.next()?;
        (kinds.contains(&words.next()?) && words.next()? == name && words.next().is_none())
            .then_some((addr, size))
    });
    let (Some((addr, size)), None) = (entries.next(), entries.next()) else {
        return Err(format!("expected one inspection symbol {name}").into());
    };
    Ok((
        usize::from_str_radix(addr, 16)?,
        usize::from_str_radix(size, 16)?,
    ))
}

pub fn bind(listing: &str, mut layout: Value, version: u8) -> Result<Value> {
    let name = format!("_RGB_INSPECT_V{version}");
    if layout["version"] != version || layout["symbol"] != name {
        return Err("unsupported inspection layout".into());
    }
    let (address, size) = symbol(listing, &name, &["B", "D"])?;
    let stride = layout["slot_size"].as_u64().ok_or("invalid slot size")?;
    if !(1..=255).contains(&stride)
        || size != 1 + 2 * stride as usize
        || !(0xc000..=0xd000 - size).contains(&address)
    {
        return Err("invalid inspection storage or work RAM address".into());
    }
    layout["address"] = json!(address);
    Ok(layout)
}

pub fn compiled(listing: &str, data: &[u8]) -> Result<Value> {
    let (start, size) = symbol(listing, "_RGB_INSPECT_SCHEMA_V1", &["T", "R"])?;
    let end = start.checked_add(size).ok_or("invalid schema length")?;
    if end > data.len().min(0x4000) {
        return Err("inspection fields outside fixed ROM".into());
    }
    let source = std::str::from_utf8(&data[start..end])?;
    if source.lines().next() != Some("game_update:u16") {
        return Err("missing inspection update counter".into());
    }
    let mut fields = vec![];
    let mut names = HashSet::new();
    let mut offset = 0;
    for line in source.lines() {
        let (name, kind) = line.split_once(':').ok_or("missing field type")?;
        if name.is_empty()
            || name.as_bytes()[0].is_ascii_digit()
            || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || !names.insert(name)
        {
            return Err("invalid or duplicate inspection field".into());
        }
        let (kind, width) = match kind {
            "u16" => ("u16le", 2),
            "bool" | "u8" => (kind, 1),
            _ => return Err("unsupported inspection field".into()),
        };
        fields.push(json!({"name":name, "type":kind, "offset":offset}));
        offset += width;
    }
    bind(
        listing,
        json!({"version":1,"symbol":"_RGB_INSPECT_V1","slot_size":offset,"fields":fields}),
        1,
    )
}

/// Decode a bounded opaque PNG for the compiler and Studio.
pub fn pixels(data: &[u8], width: u32, height: u32) -> Result<Vec<u8>> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(data));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    decoder.set_limits(png::Limits { bytes: 1024 * 1024 });
    let mut reader = decoder.read_info()?;
    if reader.info().size() != (width, height) || reader.info().animation_control.is_some() {
        return Err(format!("expected a static {width}x{height} PNG").into());
    }
    let mut pixels = vec![0; (width * height * 4) as usize];
    let frame = reader.next_frame(&mut pixels)?;
    reader.finish()?;
    let channels = frame.color_type.samples();
    let mut rgb = Vec::with_capacity((width * height * 3) as usize);
    for pixel in pixels[..frame.buffer_size()].chunks_exact(channels) {
        match pixel {
            [gray] | [gray, 255] => rgb.extend_from_slice(&[*gray; 3]),
            [r, g, b] | [r, g, b, 255] => rgb.extend_from_slice(&[*r, *g, *b]),
            _ => return Err("use opaque pixels".into()),
        }
    }
    Ok(rgb)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fields_must_match_linked_slots() {
        let source = b"game_update:u16\nx:bool";
        let listing = format!(
            "0000 {:x} T _RGB_INSPECT_SCHEMA_V1\nc000 7 D _RGB_INSPECT_V1\n",
            source.len()
        );
        assert_eq!(
            compiled(&listing, source).unwrap()["fields"][1]["offset"],
            2
        );
        for bad in [
            listing.repeat(2),
            listing.replace("c000", "cffa"),
            listing.replace("7 D", "6 D"),
            listing.replace("0000", "ffff"),
        ] {
            assert!(compiled(&bad, source).is_err());
        }
    }
}
