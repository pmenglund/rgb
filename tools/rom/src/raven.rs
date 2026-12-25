use super::*;
use art::View;
use patterns::{CARDS, FONT, GLYPHS, OBJ};

fn letter(view: &mut View, index: usize, glyph: usize) {
    for (y, bits) in FONT[glyph].iter().enumerate() {
        let i = index * 16 + 2 * y;
        view.tiles[i..i + 2].fill(bits << 2);
    }
}

fn title(view: &mut View) {
    for (i, ch) in " THE LOST RAVEN ".chars().enumerate() {
        let glyph = FONT[GLYPHS.find(ch).unwrap()];
        for j in 0..2 {
            let tile = 208 + 2 * i + j;
            for k in 0..8 {
                let y = j * 8 + k;
                let bits = if y == 0 || y == 15 {
                    0
                } else {
                    glyph[(y - 1) / 2] << 2
                };
                view.tiles[tile * 16 + k * 2] = if y < 11 { bits } else { 0 };
                view.tiles[tile * 16 + k * 2 + 1] = bits;
            }
            let pos = 32 * (2 + j) + 2 + i;
            view.map[pos] = tile as u8;
            view.attrs[pos] = 7;
        }
    }
    for (i, ch) in " PRESS START ".chars().enumerate() {
        letter(view, 240 + i, GLYPHS.find(ch).unwrap());
        view.map[15 * 32 + 3 + i] = (240 + i) as u8;
        view.attrs[15 * 32 + 3 + i] = 7;
    }
}

fn write(rom: &mut [u8], index: usize, mut view: View, lines: &[(usize, &str)]) -> Result<()> {
    view.palette[56..].copy_from_slice(&[0x44, 0x20, 3, 0x3d, 0xff, 0x29, 0xdf, 0x6f]);
    for glyph in 0..FONT.len() {
        letter(&mut view, 208 + glyph, glyph);
    }
    for &(y, text) in lines {
        if y >= 18 || text.len() > 20 {
            return Err("invalid card text".into());
        }
        let left = (20 - text.len()) / 2;
        if (50..=52).contains(&index) && y == 15 {
            view.map[y * 32..y * 32 + 20].fill(208 + GLYPHS.find(' ').unwrap() as u8);
            view.attrs[y * 32..y * 32 + 20].fill(7);
        }
        for (x, ch) in text.chars().enumerate() {
            let pos = y * 32 + left + x;
            view.map[pos] = 208 + GLYPHS.find(ch).ok_or("unsupported glyph")? as u8;
            view.attrs[pos] = 7;
        }
    }
    let start = 32768 + index * 8192;
    let page = &mut rom[start..start + 8192];
    if index == 48 {
        title(&mut view);
        page[0x1840..0x1880].copy_from_slice(&art::colors(&OBJ));
        page[0x1900..0x1d60].copy_from_slice(&art::sprites()?);
    }
    page[..4096].copy_from_slice(&view.tiles);
    page[4096..4096 + 576].copy_from_slice(&view.map);
    page[5120..5120 + 576].copy_from_slice(&view.attrs);
    page[6144..6208].copy_from_slice(&view.palette);
    Ok(())
}

pub fn views(rom: &mut [u8], export: &Path) -> Result<()> {
    let rooms = run(&mut Command::new(export))?;
    if rooms.lines().count() != 48 || CARDS.len() != 12 {
        return Err("expected 48 rooms and 12 cards".into());
    }
    for (index, line) in rooms.lines().enumerate() {
        let mut words = line.split_whitespace();
        let name = words.next().ok_or("missing landmark")?;
        let ledges = words
            .map(str::parse)
            .collect::<std::result::Result<Vec<i32>, _>>()?;
        if ledges.len() != 18 {
            return Err("expected six ledges".into());
        }
        let (r, n) = (index / 16, (index % 16) as i32);
        let lines = match (r, n) {
            (_, 0) => vec![
                (2, ["MIDGARD", "JOTUNHEIM", "ASGARD"][r]),
                (
                    16,
                    [
                        " A JUMP  HOLD GLIDE ",
                        " RIDE THE GUST ",
                        " CHAIN YOUR JUMPS ",
                    ][r],
                ),
            ],
            (0, 1) => vec![(16, " A TWICE  RAVEN ")],
            (0, 2) => vec![(16, " B  RUNE MAGIC ")],
            (_, 8) => vec![(2, " CHECKPOINT ")],
            (_, 15) => vec![(2, " UP AT THE SUMMIT ")],
            _ => vec![],
        };
        write(rom, index, art::scene(r, n, &ledges, name)?, &lines)?;
    }
    for (i, &(realm, name, lines)) in CARDS.iter().enumerate() {
        write(rom, 48 + i, art::scene(realm, 0, &[], name)?, lines)?;
    }
    Ok(())
}

pub fn pack(out: &Path, llvm: &Path) -> Result<()> {
    let mut rom = flat(Path::new("target/lost-raven.gbc"), true)?;
    let ranges = sections(llvm, Path::new("target/lost-raven.elf"))?;
    for (name, end) in [
        (".text", 0x4000),
        (".text.rrt0", 0x4000),
        (".data", 0xc100),
        (".bss", 0xc100),
    ] {
        let [addr, size] = range(&ranges, name)?;
        if addr + size > end {
            return Err(format!("{name} exceeds fixed ROM or WRAM allocation").into());
        }
    }
    rom.resize(524288, 0xff);
    views(&mut rom, &out.join("export"))?;
    rom[0x148] = 4;
    checksums(&mut rom);
    let sha = digest(&rom);
    let path = out.join("lost-raven.gbc");
    replace(&path, &rom)?;
    manifest(
        &out.join("layout.json"),
        json!({"rom_sha256":sha,"bytes":rom.len(),"scenes":60,"sections":ranges,"bank_size":16384,"views_per_bank":2,"first_view_bank":2}),
    )?;
    println!("{sha}  {}", path.display());
    Ok(())
}
