use super::*;

pub fn script(spec: &Value) -> Result<Vec<u8>> {
    let hex = spec["script"]
        .as_str()
        .ok_or("missing room script")?
        .split_whitespace()
        .collect::<String>();
    if !hex.is_ascii() || hex.len() % 2 != 0 {
        return Err("invalid script hex".into());
    }
    (0..hex.len())
        .step_by(2)
        .map(|i| Ok(u8::from_str_radix(&hex[i..i + 2], 16)?))
        .collect()
}

fn number(value: &Value) -> Result<usize> {
    Ok(value
        .as_u64()
        .ok_or("expected a nonnegative integer")?
        .try_into()?)
}

pub fn build(path: &Path, out: &Path) -> Result<()> {
    let spec: Value = serde_json::from_slice(&fs::read(path)?)?;
    let mut tiles = vec![];
    for tile in spec["tiles"].as_array().ok_or("missing tiles")? {
        let rows = tile
            .as_array()
            .filter(|r| r.len() == 8)
            .ok_or("expected eight tile rows")?;
        for row in rows {
            let pixels = row
                .as_str()
                .filter(|s| s.len() == 8 && s.bytes().all(|p| (b'0'..=b'3').contains(&p)))
                .ok_or("invalid tile row")?;
            tiles.extend(art::row(pixels.bytes().map(|p| p - b'0')));
        }
    }
    let solid = spec["solid"]
        .as_array()
        .ok_or("missing terrain")?
        .iter()
        .map(number)
        .collect::<Result<std::collections::BTreeSet<_>>>()?;
    if solid != [1, 7].into() {
        return Err("unknown solid terrain".into());
    }
    let mut cells = vec![];
    for (y, row) in spec["map"]
        .as_array()
        .filter(|m| m.len() == 18)
        .ok_or("expected 18 map rows")?
        .iter()
        .enumerate()
    {
        for (x, ch) in row
            .as_str()
            .filter(|r| r.chars().count() == 20)
            .ok_or("expected 20 columns")?
            .chars()
            .enumerate()
        {
            let id = number(&spec["legend"][ch.to_string()])?;
            if id >= tiles.len() / 16
                || ((x == 0 || x == 19 || y == 0 || y == 17) && !solid.contains(&id))
            {
                return Err("unknown tile or open perimeter".into());
            }
            cells.push(u8::try_from(id)?);
        }
    }
    if spec["player"] == spec["lantern"] {
        return Err("player and lantern must occupy distinct cells".into());
    }
    let mut positions = String::new();
    for key in ["player", "lantern"] {
        let pos = spec[key]
            .as_array()
            .filter(|a| a.len() == 2)
            .ok_or("expected coordinates")?;
        let (x, y) = (number(&pos[0])?, number(&pos[1])?);
        if !(1..19).contains(&x)
            || !(1..17).contains(&y)
            || solid.contains(&(cells[20 * y + x] as usize))
        {
            return Err("expected open interior cells".into());
        }
        for (axis, val) in [("X", x), ("Y", y)] {
            positions.push_str(&format!(
                "const {}_{axis}: u8 = {val};\n",
                key.to_uppercase()
            ));
        }
    }
    let code = script(&spec)?;
    fs::create_dir_all(out)?;
    for (name, bytes) in [
        ("tiles.bin", tiles),
        ("cells.bin", cells),
        ("script.bin", code),
        ("positions.rs", positions.into_bytes()),
    ] {
        replace(&out.join(name), &bytes)?;
    }
    Ok(())
}
