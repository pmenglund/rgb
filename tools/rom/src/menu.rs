//! RGB Arcade title, trim and controls. The linked game table supplies the labels.
use super::*;
use crate::patterns::{FONT, GLYPHS};

pub fn draw(out: &Path) -> Result<()> {
    let mut colors = vec![];
    for ink in ["f0f8ff", "ff617d", "5af8b7", "69beff", "ffca54", "98abda"] {
        colors.extend(art::colors(&["101830 384678 6679ac", ink]));
    }
    let mut tiles = vec![0; 164 * 16];
    let mut map = [0; 32 * 18];
    let mut attrs = [0; 32 * 18];
    let mut put = |x: usize, y: usize, id: u8, palette: u8| {
        map[32 * y + x] = id;
        attrs[32 * y + x] = palette;
    };
    for (ch, glyph) in GLYPHS.bytes().zip(FONT) {
        for (y, bits) in glyph.into_iter().enumerate() {
            let at = ch as usize * 16 + y * 2;
            tiles[at..at + 2].fill(bits << 2);
        }
    }
    for y in 0i32..8 {
        let d = (3 - y).abs();
        for id in 1..=3 {
            let bits = art::row((0..8).map(|x| match id {
                1 => 3 * u8::from((1..=6 - d).contains(&x) && d < 4),
                2 => u8::from(y == 3),
                _ => 3 * u8::from(x == 3 || y == 3),
            }));
            let at = id * 16 + y as usize * 2;
            tiles[at..at + 2].copy_from_slice(&bits);
        }
    }
    for y in [4, 11] {
        for x in 1..19 {
            put(x, y, if x == 1 || x == 18 { 3 } else { 2 }, 3);
        }
    }
    // Double-size letters with a one-pixel shadow.
    let mut pixels = [[0u8; 144]; 16];
    for (i, ch) in "RGB ARCADE".chars().enumerate() {
        let origin = if i < 3 { 3 + 16 * i } else { 6 + 14 * i };
        for (offset, ink) in [(1, 1), (0, 3)] {
            for (y, bits) in FONT[GLYPHS.find(ch).unwrap()].iter().enumerate() {
                for x in 0..5 {
                    if bits & (16 >> x) != 0 {
                        let left = origin + offset + 2 * x;
                        for dy in 0..2 {
                            pixels[offset + 2 * y + dy][left..left + 2].fill(ink);
                        }
                    }
                }
            }
        }
    }
    for j in 0..36 {
        let (x, y) = (j % 18, j / 18);
        for dy in 0..8 {
            let at = (128 + j) * 16 + 2 * dy;
            tiles[at..at + 2].copy_from_slice(&art::row(
                pixels[8 * y + dy][8 * x..8 * x + 8].iter().copied(),
            ));
        }
        put(
            1 + x,
            2 + y,
            128 + j as u8,
            if x < 6 { 1 + x as u8 / 2 } else { 0 },
        );
    }
    for y in [6, 8, 10] {
        put(1, y, 0, 4);
    }
    for (x, y, text, palette) in [
        (2, 13, "UP/DOWN", 3),
        (11, 13, "CHOOSE", 0),
        (2, 14, "A/START", 2),
        (11, 14, "PLAY", 0),
        (1, 15, "HOLD SELECT/START", 5),
        (1, 16, "RELEASE FOR MENU", 5),
    ] {
        for (i, ch) in text.bytes().enumerate() {
            put(x + i, y, ch, palette);
        }
    }
    for (file, data) in [
        ("colors.bin", &colors[..]),
        ("tiles.bin", &tiles[..]),
        ("map.bin", &map[..]),
        ("attrs.bin", &attrs[..]),
    ] {
        fs::write(out.join(file), data)?;
    }
    Ok(())
}
