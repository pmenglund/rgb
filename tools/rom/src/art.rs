//! Rasterize the Lost Raven scenes, then deduplicate 8×8 tiles in scan order.
use crate::{patterns::*, Result};
use std::{
    cmp::{max, min},
    collections::HashMap,
};

pub fn row(pixels: impl Iterator<Item = u8>) -> [u8; 2] {
    pixels.fold([0, 0], |[lo, hi], p| {
        [(lo << 1) | (p & 1), (hi << 1) | ((p >> 1) & 1)]
    })
}
fn rgb(s: &str) -> [u8; 3] {
    let [_, r, g, b] = u32::from_str_radix(s, 16)
        .expect("RGB888 swatch")
        .to_be_bytes();
    [r, g, b]
}
pub fn colors(palettes: &[&str]) -> Vec<u8> {
    palettes
        .iter()
        .flat_map(|s| s.split_whitespace())
        .flat_map(|swatch| {
            let [r, g, b] = rgb(swatch).map(|v| u16::from(v >> 3));
            (r | (g << 5) | (b << 10)).to_le_bytes()
        })
        .collect()
}

pub fn sprites() -> Result<Vec<u8>> {
    let mut obj = vec![0; 1120];
    for &(tile, shape) in SPRITES {
        let width = shape[0].len();
        if !matches!(width, 8 | 16)
            || shape.len() != 16
            || shape.iter().any(|r| r.len() != width)
            || tile * 16 + width * 4 > obj.len()
        {
            return Err("invalid object allocation".into());
        }
        for left in (0..width).step_by(8) {
            for (y, line) in shape.iter().enumerate() {
                let at = tile * 16 + left * 4 + y * 2;
                obj[at..at + 2].copy_from_slice(&row(line[left..left + 8]
                    .bytes()
                    .map(|b| b.saturating_sub(b'0'))));
            }
        }
    }
    Ok(obj)
}

pub struct View {
    pub tiles: [u8; 4096],
    pub map: [u8; 576],
    pub attrs: [u8; 576],
    pub palette: Vec<u8>,
}

struct Canvas {
    pixels: Vec<[u8; 256]>,
    attrs: [u8; 576],
}

impl Canvas {
    fn new(fill: u8) -> Self {
        Self {
            pixels: vec![[fill; 256]; 144],
            attrs: [0; 576],
        }
    }
    fn pixel(&mut self, x: i32, y: i32, shade: u8) {
        if (0..256).contains(&x) && (0..144).contains(&y) {
            self.pixels[y as usize][x as usize] = shade;
        }
    }
    fn line(&mut self, x: i32, y: i32, w: i32, shade: u8) {
        if w > 0 && (0..144).contains(&y) {
            self.pixels[y as usize][x.clamp(0, 256) as usize..(x + w).clamp(0, 256) as usize]
                .fill(shade);
        }
    }
    fn stamp(&mut self, x: i32, y: i32, shape: &[&str], scale: i32) {
        for (dy, r) in shape.iter().enumerate() {
            for (dx, b) in r.bytes().enumerate() {
                if b != b'.' {
                    for i in 0..scale {
                        self.line(
                            x + dx as i32 * scale,
                            y + dy as i32 * scale + i,
                            scale,
                            b - b'0',
                        );
                    }
                }
            }
        }
    }
    // The landmark changes the palette for a whole tile. Requantize the
    // landscape at its transparent edges to the closest available ink.
    fn landmark(&mut self, realm: usize, palette: usize, paint: impl FnOnce(&mut Canvas)) {
        let mut overlay = Self::new(4);
        paint(&mut overlay);
        let inks = BG[realm].map(|s| s.split_whitespace().map(rgb).collect::<Vec<_>>());
        let lut = inks.each_ref().map(|src| {
            src.iter()
                .map(|color| {
                    (0..4)
                        .min_by_key(|&i| {
                            color
                                .iter()
                                .zip(inks[palette][i])
                                .map(|(&a, b)| i32::from(a.abs_diff(b)).pow(2))
                                .sum::<i32>()
                        })
                        .unwrap() as u8
                })
                .collect::<Vec<_>>()
        });
        for (id, attr) in self.attrs.iter_mut().enumerate() {
            let (x, y) = (id % 32 * 8, id / 32 * 8);
            if overlay.pixels[y..y + 8]
                .iter()
                .all(|r| r[x..x + 8] == [4; 8])
            {
                continue;
            }
            for j in y..y + 8 {
                for i in x..x + 8 {
                    let ink = overlay.pixels[j][i];
                    let pixel = &mut self.pixels[j][i];
                    *pixel = if ink == 4 {
                        lut[*attr as usize][*pixel as usize]
                    } else {
                        ink
                    };
                }
            }
            *attr = palette as u8;
        }
    }
    fn encode(self, swatches: [&str; 7]) -> Result<View> {
        let mut ids = HashMap::new();
        let mut view = View {
            tiles: [0; 4096],
            map: [0; 576],
            attrs: self.attrs,
            palette: colors(&swatches),
        };
        view.palette.resize(64, 0);
        for (i, cell) in view.map.iter_mut().enumerate() {
            let (x, y) = (i % 32 * 8, i / 32 * 8);
            let mut tile = [0u8; 16];
            for (bytes, line) in tile
                .as_chunks_mut::<2>()
                .0
                .iter_mut()
                .zip(&self.pixels[y..y + 8])
            {
                bytes.copy_from_slice(&row(line[x..x + 8].iter().copied()));
            }
            let next = ids.len();
            let id = *ids.entry(tile).or_insert(next);
            if id >= 208 {
                return Err("landscape exceeds 208 tile budget".into());
            }
            view.tiles[id * 16..id * 16 + 16].copy_from_slice(&tile);
            *cell = id as u8;
        }
        Ok(view)
    }
}

const STAR: &[&str] = &[".3.", "333", ".3."];

fn sky(c: &mut Canvas, room: i32, moon: i32) {
    for y in 24..96 {
        c.line(0, y, 256, if y < 48 { 1 } else { 2 });
    }
    for x in (0..256).step_by(8) {
        c.line(x, 21, 5, 1);
        c.line(x + 2, 23, 6, 1);
        c.line(x, 44, 3, 2);
        c.line(x + 1, 46, 6, 2);
        c.line(x + 3, 47, 5, 2);
    }
    for i in 0..16 {
        let (x, y) = ((i * 101 + room * 27) % 256, 3 + (i * 17 + room * 7) % 37);
        if i % 5 != 0 {
            c.pixel(x, y, 3);
        } else {
            c.stamp(x, y, STAR, 1);
        }
    }
    for (i, r) in [
        3, 6, 7, 8, 9, 10, 10, 11, 11, 11, 11, 11, 11, 11, 11, 10, 10, 9, 8, 7, 6, 3,
    ]
    .into_iter()
    .enumerate()
    {
        c.line(moon - r, 21 + i as i32, r * 2, 3);
    }
    for i in 0..5 {
        let (x, y) = ((i * 79 + room * 13) % 272 - 26, 27 + i * 5 % 15);
        c.line(x + 12, y, 9, 2);
        c.line(x + 8, y + 1, 17, 2);
        c.line(x + 2, y + 2, 29, 2);
        c.line(x + 26, y + 2, 11, 2);
        c.line(x - 6, y + 4, 18, 2);
    }
}

fn peaks(c: &mut Canvas, room: i32, realm: usize) {
    c.attrs[6 * 32..11 * 32].fill(1);
    for y in 48..88 {
        c.line(0, y, 256, 0);
    }
    for x in 0..256 {
        let u = (x + room * 16) % 128;
        let d = (u % 64 - 32).abs();
        let top = if realm == 1 {
            48 + min(34, d * 2)
        } else {
            49 + d * 3 / 4 + if u >= 64 { 8 } else { 0 }
        };
        let shadow = u % 64 > 32;
        for y in top..88 {
            let snow = y < top + 4 + x / 4 % 3 && y < 71;
            let mut shade = match (snow, shadow) {
                (true, false) => 3,
                (false, true) => 2,
                _ => 1,
            };
            if shadow && (x + y / 2) % 12 < 2 && y > top + 9 {
                shade = 1;
            }
            if realm == 0 && !shadow && (x - y / 2).rem_euclid(16) < 3 && y < top + 13 {
                shade = 3;
            }
            c.pixel(x, y, shade);
        }
    }
    c.attrs[11 * 32..14 * 32].fill(2);
    for y in 88..112 {
        c.line(0, y, 256, u8::from(y >= 94));
    }
    for x in (0..256).step_by(8) {
        if realm == 0 {
            c.stamp(x, 88 + x / 8 % 3 * 2, FIR, 1);
        }
        for i in 0..8 {
            let height = 101 + x / 8 % 4 - min(i, 7 - i) * if realm == 1 { 2 } else { 1 };
            for y in height..112 {
                c.pixel(x + i, y, 2);
            }
        }
    }
    c.attrs[14 * 32..].fill(3);
    for y in 112..144 {
        c.line(0, y, 256, max(0, 2 - (y - 112) / 10) as u8);
    }
    for x in (0..256).step_by(16) {
        c.line(x, 112, 12, 3);
        c.line(x + 5, 116, 7, 3);
        c.line(x + 2, 121, 5, 1);
        c.line(x + 6, 125, 8, 2);
        c.line(x, 133, 5, 1);
        c.line(x + 9, 138, 4, 1);
    }
}

fn ship(c: &mut Canvas, cx: i32) {
    for y in 53..106 {
        let x = cx - (105 - y) / 8;
        c.line(x, y, 2, 1);
        c.pixel(x + 2, y, 3);
    }
    for y in 0..5 {
        c.line(cx - 6, 53 + y, 13 - y * 2, 2);
    }
    c.line(cx - 25, 61, 42, 1);
    for i in 0i32..33 {
        let x = cx - 23 + (i - 16).pow(2) / 34;
        let w = 36 + min(i, 32 - i) / 4;
        c.line(x - 1, 62 + i, w + 2, 1);
        for j in 0..w {
            if i < 31 + i32::from(j % 8 > 2) {
                c.pixel(x + j, 62 + i, if j / 8 % 2 == 0 { 2 } else { 3 });
            }
        }
        c.pixel(x, 62 + i, 3);
    }
    for y in 0..30 {
        c.pixel(cx - 25 - y / 3, 62 + y, 1);
        c.pixel(cx + 17 + y / 2, 62 + y, 1);
    }
    c.stamp(cx + 28, 85, BOW, 1);
    c.stamp(cx - 39, 89, STERN, 1);
    for y in 0..15 {
        let r = 34 - y * 4 / 5;
        c.line(cx - r, 97 + y, 2 * r, if y == 0 { 3 } else { 1 });
        if matches!(y, 2 | 10 | 12) {
            c.line(cx - r + 2, 97 + y, 2 * r - 4, 2);
        }
    }
    for pos in (-24..=24).step_by(8) {
        c.stamp(cx + pos - 3, 98, SHIELD, 1);
    }
}

fn cave(c: &mut Canvas, room: i32) {
    for x in 0..256 {
        let u = (x + room * 8) % 64;
        let depth = max(
            28 - 3 * (u - 12).abs(),
            max(18 - 5 * (u - 25).abs(), 36 - 2 * (u - 47).abs()),
        );
        for y in 0..depth {
            c.pixel(x, y, u8::from(y >= depth - 5) + u8::from(y >= depth - 2));
        }
    }
    for x in (0..256).step_by(32) {
        c.stamp(x + 9, 110, ICE, 1);
    }
}

fn clouds(c: &mut Canvas) {
    for x in (-32..288).step_by(32) {
        for (y, off, a, b) in [
            (84, 0, 3, 0),
            (97, 12, 3, 0),
            (117, 6, 3, 2),
            (131, 20, 2, 1),
        ] {
            for (i, r) in [4, 6, 7, 8, 8, 9, 9, 10].into_iter().enumerate() {
                for (dx, dy) in [(0, 0), (7, 3), (16, 4)] {
                    c.line(x + off + dx - r, y + i as i32 + dy, 2 * r, a);
                }
            }
            for i in 0..3 {
                c.line(x + off - 8, y + 9 + i, 32, b);
            }
        }
    }
}

fn hall(c: &mut Canvas, center: i32, floor: i32, grand: bool) {
    for index in [-2i32, -1, 1, 2, 0] {
        let x = center + index * 14;
        let height = if grand { [55, 40, 29] } else { [33, 26, 18] }[index.unsigned_abs() as usize];
        let y = floor - height;
        for i in 0..height {
            if i < 3 {
                c.line(x, y + i, 1, 3);
            } else if i < 14 {
                let r = (i - 2) * 2 / 3;
                c.line(x - r, y + i, 2 * r, 2);
                c.line(x - r, y + i, r, 3);
                c.pixel(x + r, y + i, 1);
            } else {
                c.line(x - 6, y + i, 13, 1);
                c.line(x - 5, y + i, 2, 3);
                c.line(x + 4, y + i, 1, 2);
                if i < height - 3 && i % 8 < 5 {
                    c.line(x - 1, y + i, 2, 3);
                }
            }
        }
        c.line(x - 9, y + 14, 18, 3);
        c.line(x - 8, y + 15, 16, 1);
        c.line(x - 7, floor - 3, 14, 2);
        c.line(x - 7, floor - 2, 14, 3);
    }
    if grand {
        for i in 0..21 {
            let w = min(8, i + 3);
            c.line(center - w, floor - 21 + i, 2 * w, 3);
            c.line(center - w + 2, floor - 21 + i, 2 * w - 4, 1);
        }
    }
}
fn beacon(c: &mut Canvas, x: i32, y: i32) {
    for i in 0..28 {
        let half = 5 + i / 5;
        c.line(x - half, y + i, half * 2, 1);
        c.line(x - half + 1, y + i, 3, 2);
        if i % 6 == 0 {
            c.line(x - half, y + i, half * 2, 3);
        }
        if i < 4 {
            c.line(x - 12 + i, y + i, 24 - 2 * i, if i == 1 { 2 } else { 1 });
        }
    }
    for dx in [-12, 10] {
        c.line(x + dx, y - 2, 2, 3);
        c.line(x + dx, y - 1, 2, 2);
    }
}

fn crystals(c: &mut Canvas, center: i32, floor: i32) {
    for (offset, height) in [(-15, 19), (13, 23), (-7, 25), (5, 19), (0, 27)] {
        let x = center + offset;
        for i in 0..height {
            let r = min(i / 2 + 1, 6);
            let y = floor - height + i;
            c.line(x - r, y, r * 2, 0);
            c.line(x - r + 1, y, r - 1, 2);
            c.line(x, y, r - 1, 1);
            c.pixel(x - 1, y, 3);
            if i < 10 {
                c.pixel(x - r, y, 3);
            }
        }
    }
    for y in 0..4 {
        c.line(center - 22 - y, floor - 4 + y, 44 + 2 * y, 3 - y as u8);
    }
}

fn ending(mut c: Canvas, realm: usize) -> Result<View> {
    for y in 0..144 {
        c.line(160, y, 96, 0);
    }
    let mut swatches = BG[realm];
    match realm {
        0 => {
            c.landmark(0, 5, |layer| beacon(layer, 86, 76));
            for y in 0..8 {
                let x = 56 - y * 3;
                c.line(x, 104 + y, 172 - 2 * x, if y < 2 { 3 } else { 1 });
            }
            for (dx, dy) in [(-14, -12), (0, -20), (14, -12), (21, -4), (-19, -2)] {
                c.stamp(85 + dx, 72 + dy, STAR, 1);
            }
        }
        1 => c.landmark(1, 6, |layer| crystals(layer, 80, 106)),
        _ => {
            for x in [28, 132] {
                c.landmark(2, 5, |layer| hall(layer, x, 100, false));
            }
            c.landmark(2, 6, |layer| layer.stamp(58, 42, ODIN, 2));
            swatches[6] = "291939 375DA4 FFBC51 FFFFF1";
            c.attrs[13 * 32 + 5..13 * 32 + 15].fill(5);
            for i in 0..8 {
                c.line(40, 104 + i, 80, if i % 3 == 0 { 3 } else { 1 });
            }
            for i in 0..4 {
                c.line(45, 100 + i, 70, if i == 0 { 3 } else { 2 });
            }
        }
    }
    c.encode(swatches)
}

fn fjord(c: &mut Canvas, room: i32, landmark: &str) {
    if matches!(landmark, "title" | "start") {
        c.landmark(0, 5, |layer| {
            ship(layer, if landmark == "title" { 80 } else { 112 })
        });
        return;
    }
    if (8..12).contains(&room) {
        for x in 0i32..256 {
            let wave = (x % 64 - 32).abs();
            let h = 31 - wave * wave * (48 - wave) / 1024;
            for y in h - 12..h {
                if y >= h - 3 || (x + 2 * y).rem_euclid(4) < 2 {
                    c.pixel(x, y, if y > h - 5 { 2 } else { 1 });
                }
            }
        }
    }
    if !matches!(room, 0 | 3 | 11) {
        let x = 12 + room * 56 % 168;
        for (dx, h) in [(0, 15), (12, 22), (22, 15), (33, 19), (42, 13)] {
            for i in 0..h {
                let w = (i + i % 5) / 3;
                let y = 106 - h + i;
                c.line(x + dx - w, y, 2 * w + 1, 2);
                if i % 5 < 2 {
                    c.line(x + dx - w, y, max(1, w), 3);
                }
            }
        }
    }
    if landmark == "secret" {
        for y in 48..144 {
            c.line(100, y, 32, 2);
            for n in [0, 3, 7, 14, 19, 23, 30] {
                if (y + n * 7) % 16 < 12 {
                    c.line(100 + n, y, 2 - n % 2, 3);
                }
            }
            if y > 130 {
                c.line(93 + y % 4, y, 46 - y % 4, if y % 3 == 0 { 3 } else { 2 });
            }
        }
    } else if landmark == "goal" {
        c.landmark(0, 5, |layer| beacon(layer, 212, 52));
    }
}

fn asgard(c: &mut Canvas, room: i32, landmark: &str) {
    clouds(c);
    if landmark == "goal" {
        c.landmark(2, 5, |layer| hall(layer, 212, 80, true));
    } else if room % 3 == 0 {
        for x in 0..256 {
            let d = ((x + room * 8) % 64 - 32).abs();
            let y = 69 + d * d / 64;
            c.pixel(x, y, 3);
            c.pixel(x, y + 1, 3);
            c.pixel(x, y + 2, 1);
            c.pixel(x, y + 3, 2);
            if d >= 29 {
                for yy in y + 4..102 {
                    c.pixel(x, yy, if d < 31 { 2 } else { 3 });
                }
            }
        }
    } else if room % 3 == 1 {
        hall(c, 56 + room * 57 % 144, 100, false);
    } else {
        hall(c, 36 + room * 29 % 48, 93, false);
        hall(c, 166 + room * 11 % 40, 93, false);
    }
}

pub fn scene(realm: usize, room: i32, ledges: &[i32], landmark: &str) -> Result<View> {
    let mut c = Canvas::new(0);
    let moon = match landmark {
        "title" => 137,
        "start" | "ending" => 110,
        _ => 56 + room * 57 % 144,
    };
    sky(&mut c, room, moon);
    peaks(&mut c, room, realm);
    if landmark == "ending" {
        return ending(c, realm);
    }
    match realm {
        0 => fjord(&mut c, room, landmark),
        1 => {
            cave(&mut c, room);
            match landmark {
                "gust" => c.landmark(1, 5, |layer| layer.stamp(64, 32, GIANT, 2)),
                "secret" => c.landmark(1, 6, |layer| crystals(layer, 116, 108)),
                "goal" => c.landmark(1, 6, |layer| crystals(layer, 212, 80)),
                _ => (),
            }
        }
        _ => asgard(&mut c, room, landmark),
    }
    if landmark == "checkpoint" {
        c.landmark(realm, 5, |layer| layer.stamp(40, 80, STONE, 1));
    }
    for ledge in ledges.as_chunks::<3>().0 {
        let (x, y, width) = (ledge[0], ledge[1], ledge[2]);
        if !(0..32).contains(&x) || !(5..=16).contains(&y) || !(1..=32 - x).contains(&width) {
            return Err("invalid ledge".into());
        }
        let wood = realm == 0 && landmark == "start" && x == 0;
        let tile = if wood {
            WOOD
        } else if realm == 2 {
            GOLD
        } else {
            ROCK
        };
        for i in 0..width {
            let (px, py) = ((x + i) * 8, y * 8);
            c.attrs[(y * 32 + x + i) as usize] = if wood || (realm == 2 && (i + room) % 4 < 2) {
                6
            } else {
                4
            };
            c.stamp(px, py, tile, 1);
            for (edge, dx) in [(0, 0), (width - 1, 7)] {
                if i == edge {
                    for j in 1..4 {
                        c.pixel(px + dx, py + j, 3 - j as u8);
                    }
                }
            }
        }
    }
    let mut swatches = BG[realm];
    if room >= 4 {
        swatches[..4].copy_from_slice(&LIGHT[realm][room as usize / 4 - 1]);
    }
    c.encode(swatches)
}
