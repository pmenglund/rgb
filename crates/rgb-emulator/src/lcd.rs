//! Scanline renderer for DMG and CGB backgrounds, window and objects. See docs/journal/RP02 for timing limits.
use crate::color::{Color, Palette};
pub const WIDTH: usize = 160;
pub const HEIGHT: usize = 144;
pub const FRAME_CYCLES: u64 = 456 * 154;
const VBLANK: u32 = 456 * 144;

pub(crate) struct Lcd {
    pub color: Option<Color>,
    regs: [u8; 12],
    dots: u32,
    next_event: u32,
    stat_line: bool,
    window_started: bool,
    window_row: usize,
    drawing: Box<[u8]>,
    pub pixels: Box<[u8]>,
    pub frames: u64,
    pub interrupts: u64,
    pub last_irq_line: Option<u8>,
}

impl Lcd {
    pub fn new(cgb: bool) -> Self {
        Self {
            color: cgb.then(Color::new),
            regs: [0x91, 0, 0, 0, 0, 0, 0xff, 0xfc, 0xff, 0xff, 0, 0],
            dots: 0,
            next_event: 80,
            stat_line: false,
            window_started: true,
            window_row: 0,
            frames: 0,
            interrupts: 0,
            last_irq_line: None,
            drawing: vec![255; WIDTH * HEIGHT * 3].into_boxed_slice(),
            pixels: vec![255; WIDTH * HEIGHT * 3].into_boxed_slice(),
        }
    }

    pub fn enabled(&self) -> bool {
        self.regs[0] & 0x80 != 0
    }

    pub fn until_hblank_dma(&self) -> u64 {
        if self.enabled()
            && self.dots < VBLANK
            && self
                .color
                .as_ref()
                .is_some_and(|c| c.transfer.waiting_for_hblank())
        {
            let dot = self.dots % 456;
            if dot < 252 {
                return u64::from(252 - dot);
            }
        }
        u64::MAX
    }

    pub fn remaining(&self) -> u64 {
        if self.enabled() {
            FRAME_CYCLES - u64::from(self.dots)
        } else {
            u64::MAX
        }
    }

    fn ly(&self) -> u8 {
        if self.dots >= 153 * 456 + 4 {
            0
        } else {
            (self.dots / 456) as u8
        }
    }

    pub fn mode(&self) -> u8 {
        if !self.enabled() {
            return 0;
        }
        if self.dots >= VBLANK {
            return 1;
        }
        match self.dots % 456 {
            0..=79 => 2,
            80..=251 => 3,
            _ => 0,
        }
    }

    fn stat_irq(&mut self) -> u8 {
        let mode = self.mode();
        let active = self.enabled()
            && ((mode < 3 && self.regs[1] & (8 << mode) != 0)
                || (self.regs[1] & 64 != 0 && self.regs[5] == self.ly()));
        let rising = active && !self.stat_line;
        self.stat_line = active;
        if rising {
            2
        } else {
            0
        }
    }

    pub fn read(&self, address: u16) -> u8 {
        match address {
            0xff41 => {
                0x80 | self.regs[1] | self.mode() | (u8::from(self.regs[5] == self.ly()) << 2)
            }
            0xff44 => self.ly(),
            _ => self.regs[(address - 0xff40) as usize],
        }
    }

    pub fn write(&mut self, address: u16, value: u8) -> u8 {
        match address {
            0xff40 => {
                if (self.regs[0] ^ value) & 0x80 != 0 {
                    self.dots = 0;
                    self.next_event = 80;
                    self.window_started = self.regs[10] == 0;
                    self.window_row = 0;
                }
                if self.color.is_some() && value & 32 == 0 {
                    self.window_started = false;
                }
                self.regs[0] = value;
            }
            0xff41 => self.regs[1] = value & 0x78,
            0xff44 => return 0,
            _ => self.regs[(address - 0xff40) as usize] = value,
        }
        self.stat_irq()
    }

    #[inline]
    pub fn tick(&mut self, vram: &[u8; 8192], oam: &[u8; 160], dots: u32) -> u8 {
        if !self.enabled() {
            return 0;
        }
        // A machine cycle is at most four dots, the shortest gap between
        // events. A speed switch may leave two dots past the boundary.
        let end = self.dots + dots;
        if end < self.next_event {
            self.dots = end;
            return 0;
        }
        let extra = end - self.next_event;
        self.dots = self.next_event;
        let irq = self.boundary(vram, oam);
        self.dots += extra;
        irq
    }

    fn boundary(&mut self, vram: &[u8; 8192], oam: &[u8; 160]) -> u8 {
        if self.dots == FRAME_CYCLES as u32 {
            self.dots = 0;
            self.window_row = 0;
            self.window_started = false;
            self.frames += 1;
            // No lines are drawn during VBlank. Publish the completed scanout
            // here and recycle the old front buffer for the next frame.
            std::mem::swap(&mut self.drawing, &mut self.pixels);
        }
        let mut irq = 0;
        if self.dots >= VBLANK {
            if self.dots == VBLANK {
                irq = 1;
            }
            // LY reports zero after the first four dots of line 153.
            self.next_event = match self.dots {
                d if d == 153 * 456 => d + 4,
                d if d > 153 * 456 => FRAME_CYCLES as u32,
                d => d + 456,
            };
        } else {
            self.next_event = self.dots
                + match self.dots % 456 {
                    0 => {
                        if self.ly() == self.regs[10] {
                            self.window_started = true;
                        }
                        80
                    }
                    80 => 252 - 80,
                    252 => {
                        self.draw_line(vram, oam);
                        if let Some(c) = &mut self.color {
                            c.transfer.hblank();
                        }
                        456 - 252
                    }
                    _ => unreachable!(),
                };
        }
        irq | self.stat_irq()
    }

    fn draw_line(&mut self, vram: &[u8; 8192], oam: &[u8; 160]) {
        let line = self.ly() as usize;
        let control = self.regs[0];
        let start = line * WIDTH * 3;
        let row = &mut self.drawing[start..start + WIDTH * 3];
        let mut bg = [Background::Transparent; WIDTH];
        if self.color.is_some() || control & 1 != 0 {
            let wx = self.regs[11] as usize;
            let window = control & 0x20 != 0 && self.window_started && wx < WIDTH + 7;
            let split = if window { wx.saturating_sub(7) } else { WIDTH };
            let layer = Layer {
                vram,
                color: self.color.as_ref(),
                unsigned: control & 16 != 0,
                mono: mono_palette(self.regs[7]),
            };
            layer.draw(
                &mut row[..split * 3],
                &mut bg[..split],
                self.regs[3] as usize,
                (line + self.regs[2] as usize) & 255,
                control & 8 != 0,
            );
            if window {
                layer.draw(
                    &mut row[split * 3..],
                    &mut bg[split..],
                    split + 7 - wx,
                    self.window_row,
                    control & 64 != 0,
                );
                self.window_row += 1;
            }
        } else {
            row.fill(255);
        }
        if control & 2 != 0 {
            objects(
                row,
                &mut bg,
                line,
                vram,
                oam,
                &self.regs,
                self.color.as_ref(),
            );
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Background {
    Transparent,
    Normal,
    Priority,
    Object,
}

struct Layer<'a> {
    vram: &'a [u8; 8192],
    color: Option<&'a Color>,
    unsigned: bool,
    mono: Palette,
}

impl Layer<'_> {
    fn draw(&self, row: &mut [u8], bg: &mut [Background], mut px: usize, py: usize, high: bool) {
        let map = (if high { 0x1c00 } else { 0x1800 }) + py / 8 * 32;
        let mut x = 0;
        while x < bg.len() {
            // Read the map, tile row and palette once for the visible part of this tile.
            let offset = map + ((px / 8) & 31);
            let id = self.vram[offset];
            let attr = self.color.map_or(0, |c| c.vram[offset]);
            let tile = if self.unsigned {
                id as usize
            } else {
                (256 + id as i8 as i16) as usize
            };
            let ty = (py & 7) ^ if attr & 64 != 0 { 7 } else { 0 };
            let addr = tile * 16 + ty * 2;
            let data = video(self.vram, self.color, attr);
            let (mut lo, mut hi) = (data[addr], data[addr + 1]);
            if attr & 32 != 0 {
                lo = lo.reverse_bits();
                hi = hi.reverse_bits();
            }
            let palette = self.color.map_or(&self.mono, |c| c.palette(false, attr));
            let priority = if attr & 128 != 0 {
                Background::Priority
            } else {
                Background::Normal
            };
            let skip = px & 7;
            let count = (8 - skip).min(bg.len() - x);
            let pixels = &mut row[x * 3..(x + count) * 3];
            let flags = &mut bg[x..x + count];
            let priorities = [Background::Transparent, priority, priority, priority];
            let mut draw = |i: usize, bit: usize| {
                let index = (((lo >> bit) & 1) | (((hi >> bit) & 1) << 1)) as usize;
                pixels[3 * i..3 * i + 3].copy_from_slice(&palette[index]);
                flags[i] = priorities[index];
            };
            // Keep the common, complete tile loop a fixed width so each
            // plane shift can compile to a constant bit extraction.
            if count == 8 && (lo | hi) == 0 {
                for i in 0..8 {
                    pixels[i * 3..i * 3 + 3].copy_from_slice(&palette[0]);
                }
                flags.fill(Background::Transparent);
            } else if count == 8 {
                for i in 0..8 {
                    draw(i, 7 - i);
                }
            } else {
                for i in 0..count {
                    draw(i, 7 - skip - i);
                }
            }
            x += count;
            px += count;
        }
    }
}

fn video<'a>(vram: &'a [u8; 8192], color: Option<&'a Color>, attr: u8) -> &'a [u8; 8192] {
    match color {
        Some(c) if attr & 8 != 0 => &c.vram,
        _ => vram,
    }
}

fn mono_palette(palette: u8) -> Palette {
    [0, 1, 2, 3].map(|index| [255 - 85 * ((palette >> (2 * index)) & 3); 3])
}

fn objects(
    row: &mut [u8],
    bg: &mut [Background; WIDTH],
    line: usize,
    vram: &[u8; 8192],
    oam: &[u8; 160],
    regs: &[u8; 12],
    color: Option<&Color>,
) {
    let height = if regs[0] & 4 != 0 { 16 } else { 8 };
    // Select by OAM order, even for objects off the left or right edge.
    let mut visible = [[0; 4]; 10];
    let mut count = 0;
    for obj in oam.chunks_exact(4) {
        if (line + 16).wrapping_sub(obj[0] as usize) < height {
            visible[count].copy_from_slice(obj);
            count += 1;
            if count == 10 {
                break;
            }
        }
    }
    let visible = &mut visible[..count];
    if color.is_none() {
        // The leftmost DMG object wins, retaining OAM order for ties.
        visible.sort_by_key(|obj| obj[1]);
    }
    for obj in visible {
        let flags = obj[3];
        let mut y = line + 16 - obj[0] as usize;
        if flags & 64 != 0 {
            y = height - 1 - y;
        }
        let tile = if height == 16 { obj[2] & !1 } else { obj[2] };
        let data = video(vram, color, flags);
        let addr = tile as usize * 16 + y * 2;
        let (lo, hi) = (data[addr], data[addr + 1]);
        let mono = mono_palette(regs[8 + usize::from((flags >> 4) & 1)]);
        let palette = color.map_or(&mono, |c| c.palette(true, flags));
        for dx in 0..8 {
            let x = (obj[1] as usize + dx).wrapping_sub(8);
            if x >= WIDTH || bg[x] == Background::Object {
                continue;
            }
            let bit = if flags & 32 != 0 { dx } else { 7 - dx };
            let index = ((lo >> bit) & 1) | (((hi >> bit) & 1) << 1);
            if index == 0 {
                continue;
            }
            let behind = regs[0] & 1 != 0
                && bg[x] != Background::Transparent
                && (flags & 128 != 0 || bg[x] == Background::Priority);
            // Even when the BG hides the winner, lower objects cannot draw here.
            bg[x] = Background::Object;
            if !behind {
                row[x * 3..x * 3 + 3].copy_from_slice(&palette[index as usize]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_change_preserves_stat_edges_and_early_line_zero() {
        let mut lcd = Lcd::new(true);
        let vram = [0; 8192];
        let oam = [0; 160];
        assert_eq!(lcd.write(0xff41, 0x48), 2); // LYC=0 and HBlank
        assert_eq!(lcd.tick(&vram, &oam, 2), 0);
        for step in 1..=FRAME_CYCLES as u32 / 4 {
            let boundary = step * 4;
            let irq = lcd.tick(&vram, &oam, 4);
            let expected = if boundary == VBLANK {
                1
            } else if (boundary > 456 && boundary < VBLANK && boundary % 456 == 252)
                || boundary == 153 * 456 + 4
            {
                2
            } else {
                0
            };
            assert_eq!(irq, expected, "dot {boundary}");
        }
        assert_eq!(lcd.frames, 1);
        assert_eq!(lcd.dots, 2);
        assert_eq!(lcd.read(0xff44), 0);
        for _ in 0..100 {
            lcd.tick(&vram, &oam, 4);
        }
        lcd.write(0xff40, 0);
        lcd.write(0xff40, 0x91);
        lcd.write(0xff45, 1);
        for _ in 0..62 {
            assert_eq!(lcd.tick(&vram, &oam, 4), 0);
        }
        assert_eq!(lcd.tick(&vram, &oam, 4), 2);
    }

    #[test]
    fn clipped_window_uses_the_right_columns_of_a_flipped_color_tile() {
        let mut lcd = Lcd::new(true);
        let mut vram = [0; 8192];
        lcd.write(0xff40, 0xf1);
        lcd.write(0xff4b, 4); // Three window pixels are off the left edge.
        vram[0x1c00] = 1;
        let c = lcd.color.as_mut().unwrap();
        c.vram[0x1c00] = 0x6b; // Both flips, bank one, palette three.
        c.vram[16 + 14] = 0b1000_1000;
        c.write(0xff68, 0x80 | (3 * 8 + 2), 0);
        c.write(0xff69, 31, 0);
        c.write(0xff69, 0, 0);
        lcd.draw_line(&vram, &[0; 160]);
        assert_eq!(&lcd.drawing[..3], &[255, 0, 0]);
        assert_eq!(&lcd.drawing[3..12], &[255; 9]);
        assert_eq!(&lcd.drawing[12..15], &[255, 0, 0]);
        assert_eq!(&lcd.drawing[15..18], &[255; 3]);
    }

    #[test]
    fn hidden_sprites_count_and_transparent_pixels_let_the_next_object_show() {
        let mut lcd = Lcd::new(false);
        let mut vram = [0; 8192];
        vram[16] = 0x80;
        vram[33] = 0xff;
        lcd.write(0xff40, 0x92);
        lcd.write(0xff47, 0xff);
        lcd.write(0xff48, 0xe4);
        let mut oam = [0; 160];
        for obj in oam[..40].chunks_exact_mut(4) {
            obj[0] = 16;
        }
        oam[40..44].copy_from_slice(&[16, 8, 2, 0]);
        lcd.draw_line(&vram, &oam);
        assert_eq!(lcd.drawing[0], 255);
        oam[..8].copy_from_slice(&[16, 8, 1, 0, 16, 8, 2, 0]);
        lcd.draw_line(&vram, &oam);
        assert_eq!(&lcd.drawing[..6], &[170, 170, 170, 85, 85, 85]);
    }

    #[test]
    fn flipped_tall_winner_masks_lower_object_even_behind_background() {
        let mut lcd = Lcd::new(false);
        let mut vram = [0; 8192];
        vram[0] = 0x80;
        vram[3 * 16 + 15] = 3; // Bottom right pixels of tile 3
        vram[4 * 16] = 0xff;
        vram[4 * 16 + 1] = 0xff;
        lcd.write(0xff40, 0x97);
        lcd.write(0xff47, 0xe4);
        lcd.write(0xff48, 0xe4);
        let mut oam = [0; 160];
        oam[..8].copy_from_slice(&[16, 8, 4, 0, 16, 7, 3, 0xe0]);
        lcd.draw_line(&vram, &oam);
        assert_eq!(&lcd.drawing[..6], &[170, 170, 170, 0, 0, 0]);
        oam[5] = 8;
        oam.swap(2, 6);
        oam.swap(3, 7);
        lcd.draw_line(&vram, &oam);
        assert_eq!(&lcd.drawing[..6], &[170, 170, 170, 85, 85, 85]);
    }

    #[test]
    fn wy_is_sampled_at_the_start_of_a_line_and_remains_latched_until_next_frame() {
        let mut lcd = Lcd::new(false);
        let mut vram = [0; 8192];
        vram[0x1c00] = 1;
        vram[16] = 0x80;
        lcd.write(0xff40, 0xf1);
        lcd.write(0xff47, 0xe4);
        lcd.write(0xff4b, 7);
        let oam = [0; 160];
        lcd.tick(&vram, &oam, 4);
        // Entry has already sampled WY=LY=0. Changing WY mid-line
        // cannot clear that condition on DMG (Pan Docs, Window).
        lcd.write(0xff4a, 1);
        for _ in 1..FRAME_CYCLES / 4 {
            lcd.tick(&vram, &oam, 4);
        }
        assert_eq!(lcd.pixels[0], 170);
        // On the next frame WY=1 before line zero starts.
        for _ in 0..FRAME_CYCLES / 4 {
            lcd.tick(&vram, &oam, 4);
        }
        assert_eq!(lcd.pixels[0], 255);
        assert_eq!(lcd.pixels[WIDTH * 3], 170);
    }

    #[test]
    fn hidden_window_pauses_its_tile_row() {
        let mut lcd = Lcd::new(false);
        let mut vram = [0; 8192];
        vram[0x1c00] = 1;
        vram[18] = 0x80;
        lcd.write(0xff40, 0xf1);
        lcd.write(0xff47, 0xe4);
        lcd.write(0xff4b, 7);
        lcd.draw_line(&vram, &[0; 160]);
        lcd.dots = 456;
        lcd.write(0xff4b, 167);
        lcd.draw_line(&vram, &[0; 160]);
        lcd.dots = 912;
        lcd.write(0xff4b, 7);
        lcd.draw_line(&vram, &[0; 160]);
        assert_eq!(lcd.drawing[WIDTH * 6], 170);
        assert_eq!(lcd.window_row, 2);
    }

    #[test]
    fn scroll_wraps_in_both_axes_and_uses_signed_tiles_and_palette() {
        let mut lcd = Lcd::new(false);
        let mut vram = [0; 8192];
        lcd.write(0xff40, 0x89); // Upper map, signed tile IDs
        lcd.write(0xff42, 255);
        lcd.write(0xff43, 255);
        lcd.write(0xff47, 0x1b); // Reverse the four shades
        vram[0x1fff] = 0xff;
        vram[0x0ffe] = 1; // Tile -1, row seven, column seven
        vram[0x100f] = 0x80; // Tile zero, row seven, column zero
        vram[0x1000] = 0x80;
        vram[0x1001] = 0x80;
        for _ in 0..FRAME_CYCLES / 4 {
            lcd.tick(&vram, &[0; 160], 4);
        }
        assert_eq!(&lcd.pixels[..6], &[85, 85, 85, 170, 170, 170]);
        assert_eq!(
            &lcd.pixels[WIDTH * 3..WIDTH * 3 + 6],
            &[0, 0, 0, 255, 255, 255]
        );
    }

    #[test]
    fn stat_is_edge_triggered_across_coincident_sources() {
        let mut lcd = Lcd::new(false);
        assert_eq!(lcd.write(0xff41, 0x60), 2);
        assert_eq!(lcd.write(0xff41, 0x60), 0);
        let vram = [0; 8192];
        for _ in 0..113 {
            assert_eq!(lcd.tick(&vram, &[0; 160], 4), 0);
        }
        // LY stops matching at the same time as mode 2 starts.
        assert_eq!(lcd.tick(&vram, &[0; 160], 4), 0);
        assert_eq!(lcd.read(0xff44), 1);
        assert_eq!(lcd.write(0xff40, 0), 0);
        assert_eq!(lcd.read(0xff44), 0);
        assert_eq!(lcd.write(0xff40, 0x91), 2);
    }
}
