//! Scanline renderer for the DMG background. See docs/journal/RP02 for timing limits.
pub const WIDTH: usize = 160;
pub const HEIGHT: usize = 144;
pub const FRAME_CYCLES: u64 = 456 * 154;
const VBLANK: u32 = 456 * 144;

pub(crate) struct Lcd {
    regs: [u8; 12],
    dots: u32,
    stat_line: bool,
    drawing: Box<[u8]>,
    pub pixels: Box<[u8]>,
    frozen: Box<[u8]>,
    pub frames: u64,
    pub interrupts: u64,
    pub last_irq_line: Option<u8>,
}

impl Lcd {
    pub fn new() -> Self {
        Self {
            regs: [0x91, 0, 0, 0, 0, 0, 0xff, 0xfc, 0xff, 0xff, 0, 0],
            dots: 0,
            stat_line: false,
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
                }
                self.regs[0] = value;
            }
            0xff41 => self.regs[1] = value & 0x78,
            0xff44 => return 0,
            _ => self.regs[(address - 0xff40) as usize] = value,
        }
        self.stat_irq()
    }

    pub fn tick(&mut self, vram: &[u8; 8192]) -> u8 {
        if !self.enabled() {
            return 0;
        }
        self.dots += 4;
        if self.dots == FRAME_CYCLES as u32 {
            self.dots = 0;
            self.frames += 1;
            std::mem::swap(&mut self.frozen, &mut self.pixels);
        }
        let mut irq = 0;
        if self.dots < VBLANK && self.dots % 456 == 252 {
            self.draw_line(vram);
        } else if self.dots == VBLANK {
            // Preserve the scanout even when VBlank changes the tile map.
            std::mem::swap(&mut self.drawing, &mut self.frozen);
            irq = 1;
        }
        irq | self.stat_irq()
    }

    fn draw_line(&mut self, vram: &[u8; 8192]) {
        let line = self.ly();
        let y = line.wrapping_add(self.regs[2]) as usize;
        let control = self.regs[0];
        let map = if control & 8 == 0 { 0x1800 } else { 0x1c00 };
        let begin = line as usize * WIDTH * 3;
        let row = &mut self.drawing[begin..begin + WIDTH * 3];
        if control & 1 == 0 {
            row.fill(255);
            return;
        }
        for (screen_x, pixel) in row.chunks_exact_mut(3).enumerate() {
            let x = (screen_x + self.regs[3] as usize) & 255;
            let id = vram[map + (y / 8) * 32 + x / 8];
            let tile = if control & 0x10 != 0 {
                id as usize
            } else {
                (256 + id as i8 as i16) as usize
            };
            let offset = tile * 16 + (y % 8) * 2;
            let shift = 7 - x % 8;
            let index = ((vram[offset] >> shift) & 1) | (((vram[offset + 1] >> shift) & 1) << 1);
            pixel.fill(255 - 85 * ((self.regs[7] >> (2 * index)) & 3));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_wraps_in_both_axes_and_uses_signed_tiles_and_palette() {
        let mut lcd = Lcd::new();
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
            lcd.tick(&vram);
        }
        assert_eq!(&lcd.pixels[..6], &[85, 85, 85, 170, 170, 170]);
        assert_eq!(
            &lcd.pixels[WIDTH * 3..WIDTH * 3 + 6],
            &[0, 0, 0, 255, 255, 255]
        );
    }

    #[test]
    fn stat_is_edge_triggered_across_coincident_sources() {
        let mut lcd = Lcd::new();
        assert_eq!(lcd.write(0xff41, 0x60), 2);
        assert_eq!(lcd.write(0xff41, 0x60), 0);
        let vram = [0; 8192];
        for _ in 0..113 {
            assert_eq!(lcd.tick(&vram), 0);
        }
        // LY stops matching at the same time as mode 2 starts.
        assert_eq!(lcd.tick(&vram), 0);
        assert_eq!(lcd.read(0xff44), 1);
        assert_eq!(lcd.write(0xff40, 0), 0);
        assert_eq!(lcd.read(0xff44), 0);
        assert_eq!(lcd.write(0xff40, 0x91), 2);
    }
}
