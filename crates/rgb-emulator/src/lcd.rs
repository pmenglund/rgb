//! Scanline renderer for DMG and CGB backgrounds, window and objects. See docs/journal/RP02 for timing limits.
use crate::color::Color;
pub const WIDTH: usize = 160;
pub const HEIGHT: usize = 144;
pub const FRAME_CYCLES: u64 = 456 * 154;
const VBLANK: u32 = 456 * 144;

pub(crate) struct Lcd {
    pub color: Option<Color>,
    regs: [u8; 12],
    dots: u32,
    stat_line: bool,
    window_started: bool,
    window_row: usize,
    drawing: Box<[u8]>,
    pub pixels: Box<[u8]>,
    frozen: Box<[u8]>,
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
            stat_line: false,
            window_started: true,
            window_row: 0,
            frames: 0,
            interrupts: 0,
            last_irq_line: None,
            drawing: vec![255; WIDTH * HEIGHT * 3].into_boxed_slice(),
            frozen: vec![255; WIDTH * HEIGHT * 3].into_boxed_slice(),
            pixels: vec![255; WIDTH * HEIGHT * 3].into_boxed_slice(),
        }
    }

    pub fn enabled(&self) -> bool {
        self.regs[0] & 0x80 != 0
    }

    pub fn until_hblank_dma(&self) -> u64 {
        let dot = self.dots % 456;
        if self.enabled()
            && self.dots < VBLANK
            && dot < 252
            && self
                .color
                .as_ref()
                .is_some_and(|c| c.transfer.waiting_for_hblank())
        {
            u64::from(252 - dot)
        } else {
            u64::MAX
        }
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

    pub fn tick(&mut self, vram: &[u8; 8192], oam: &[u8; 160], dots: u32) -> u8 {
        if !self.enabled() {
            return 0;
        }
        // A switch back to normal speed can leave the LCD two dots
        // out of phase. Cross each mode/line boundary exactly once.
        if dots == 4 && self.dots & 3 == 2 {
            return self.tick(vram, oam, 2) | self.tick(vram, oam, 2);
        }
        self.dots += dots;
        if self.dots == FRAME_CYCLES as u32 {
            self.dots = 0;
            self.window_row = 0;
            self.window_started = false;
            self.frames += 1;
            std::mem::swap(&mut self.frozen, &mut self.pixels);
        }
        if self.dots < VBLANK && self.dots % 456 == 0 && self.ly() == self.regs[10] {
            self.window_started = true;
        }
        let mut irq = 0;
        if self.dots < VBLANK && self.dots % 456 == 252 {
            self.draw_line(vram, oam);
            if let Some(c) = &mut self.color {
                c.transfer.hblank();
            }
        } else if self.dots == VBLANK {
            // Preserve the scanout even when VBlank changes the tile map.
            std::mem::swap(&mut self.drawing, &mut self.frozen);
            irq = 1;
        }
        irq | self.stat_irq()
    }

    fn draw_line(&mut self, vram: &[u8; 8192], oam: &[u8; 160]) {
        let line = self.ly() as usize;
        let control = self.regs[0];
        let start = line * WIDTH * 3;
        let row = &mut self.drawing[start..start + WIDTH * 3];
        let mut bg = [Background::default(); WIDTH];
        let enabled = self.color.is_some() || control & 1 != 0;
        let wx = self.regs[11] as usize;
        let window = enabled && control & 0x20 != 0 && self.window_started && wx < WIDTH + 7;
        for (x, pixel) in row.chunks_exact_mut(3).enumerate() {
            if enabled {
                let (px, py, high) = if window && x + 7 >= wx {
                    (x + 7 - wx, self.window_row, control & 64 != 0)
                } else {
                    (
                        (x + self.regs[3] as usize) & 255,
                        (line + self.regs[2] as usize) & 255,
                        control & 8 != 0,
                    )
                };
                let map = if high { 0x1c00 } else { 0x1800 };
                let offset = map + py / 8 * 32 + px / 8;
                let id = vram[offset];
                let attr = self.color.as_ref().map_or(0, |c| c.vram[offset]);
                let tile = if control & 16 != 0 {
                    id as usize
                } else {
                    (256 + id as i8 as i16) as usize
                };
                let data = video(vram, self.color.as_ref(), attr);
                let tx = (px & 7) ^ if attr & 32 != 0 { 7 } else { 0 };
                let ty = (py & 7) ^ if attr & 64 != 0 { 7 } else { 0 };
                let index = tile_pixel(data, tile, tx, ty);
                let rgb = match &self.color {
                    None => [shade(self.regs[7], index); 3],
                    Some(c) => c.rgb(false, attr, index),
                };
                bg[x] = Background { index, attr, rgb };
            }
            pixel.copy_from_slice(&bg[x].rgb);
        }
        if window {
            self.window_row += 1;
        }
        if control & 2 != 0 {
            objects(row, &bg, line, vram, oam, &self.regs, self.color.as_ref());
        }
    }
}

#[derive(Clone, Copy)]
struct Background {
    index: u8,
    attr: u8,
    rgb: [u8; 3],
}
impl Default for Background {
    fn default() -> Self {
        Self {
            index: 0,
            attr: 0,
            rgb: [255; 3],
        }
    }
}

fn video<'a>(vram: &'a [u8; 8192], color: Option<&'a Color>, attr: u8) -> &'a [u8; 8192] {
    match color {
        Some(c) if attr & 8 != 0 => &c.vram,
        _ => vram,
    }
}

fn shade(palette: u8, index: u8) -> u8 {
    255 - 85 * ((palette >> (2 * index)) & 3)
}

fn tile_pixel(vram: &[u8; 8192], tile: usize, x: usize, y: usize) -> u8 {
    let addr = tile * 16 + y * 2;
    ((vram[addr] >> (7 - x)) & 1) | (((vram[addr + 1] >> (7 - x)) & 1) << 1)
}

fn objects(
    row: &mut [u8],
    bg: &[Background; WIDTH],
    line: usize,
    vram: &[u8; 8192],
    oam: &[u8; 160],
    regs: &[u8; 12],
    color: Option<&Color>,
) {
    let height = if regs[0] & 4 != 0 { 16 } else { 8 };
    let mut winner = [u8::MAX; WIDTH];
    // Select by OAM order, even for objects off the left or right edge.
    let visible = oam
        .chunks_exact(4)
        .filter(|obj| (line + 16).wrapping_sub(obj[0] as usize) < height);
    for obj in visible.take(10) {
        let flags = obj[3];
        let mut y = line + 16 - obj[0] as usize;
        if flags & 64 != 0 {
            y = height - 1 - y;
        }
        let tile = if height == 16 { obj[2] & !1 } else { obj[2] };
        for dx in 0..8 {
            let x = (obj[1] as usize + dx).wrapping_sub(8);
            let priority = if color.is_some() { 0 } else { obj[1] };
            if x >= WIDTH || priority >= winner[x] {
                continue;
            }
            let tx = if flags & 32 != 0 { 7 - dx } else { dx };
            let index = tile_pixel(video(vram, color, flags), tile as usize, tx, y);
            if index == 0 {
                continue;
            }
            // Resolve object priority before testing the winning pixel against BG.
            winner[x] = priority;
            let behind = regs[0] & 1 != 0 && bg[x].index != 0 && (flags | bg[x].attr) & 128 != 0;
            let rgb = if behind {
                bg[x].rgb
            } else if let Some(c) = color {
                c.rgb(true, flags, index)
            } else {
                [shade(regs[8 + usize::from((flags >> 4) & 1)], index); 3]
            };
            row[x * 3..x * 3 + 3].copy_from_slice(&rgb);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
