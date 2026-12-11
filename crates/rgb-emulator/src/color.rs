//! Enhanced-mode video registers. See docs/journal/RP09 for source facts.
pub(crate) type Palette = [[u8; 3]; 4];

pub(crate) struct Color {
    pub vram: Box<[u8; 8192]>,
    pub bank: u8,
    pub wram: u8,
    pub speed_armed: bool,
    pub double: bool,
    pub switching: u16,
    pub transfer: Transfer,
    index: [u8; 2],
    palettes: [[u8; 64]; 2],
    decoded: [[Palette; 8]; 2],
}

impl Color {
    pub fn new() -> Self {
        Self {
            vram: Box::new([0; 8192]),
            bank: 0,
            wram: 1,
            speed_armed: false,
            double: false,
            switching: 0,
            transfer: Transfer::default(),
            index: [0; 2],
            palettes: [[0xff; 64]; 2],
            decoded: [[[[255; 3]; 4]; 8]; 2],
        }
    }

    pub fn read(&self, addr: u16, mode: u8) -> u8 {
        let kind = (addr as usize >> 1) & 1;
        match addr {
            0xff4d => 0x7e | ((self.double as u8) << 7) | self.speed_armed as u8,
            0xff4f => 0xfe | self.bank,
            0xff55 => self.transfer.status(),
            0xff68 | 0xff6a => self.index[kind] | 0x40,
            0xff69 | 0xff6b if mode != 3 => self.palettes[kind][usize::from(self.index[kind] & 63)],
            0xff6c => 0xfe,
            0xff70 => 0xf8 | self.wram,
            _ => 0xff,
        }
    }

    pub fn write(&mut self, addr: u16, value: u8, mode: u8) {
        let kind = (addr as usize >> 1) & 1;
        match addr {
            0xff4d => self.speed_armed = value & 1 != 0,
            0xff4f => self.bank = value & 1,
            0xff51..=0xff55 => self.transfer.write(addr, value, mode),
            0xff68 | 0xff6a => self.index[kind] = value & 0xbf,
            0xff69 | 0xff6b => {
                let index = self.index[kind];
                if mode != 3 {
                    let offset = usize::from(index & 63);
                    let ram = &mut self.palettes[kind];
                    ram[offset] = value;
                    // The next scanline can see either byte change independently.
                    let color = u16::from_le_bytes([ram[offset & !1], ram[offset | 1]]);
                    self.decoded[kind][offset / 8][offset / 2 % 4] = [0, 5, 10].map(|shift| {
                        let v = ((color >> shift) & 31) as u8;
                        (v << 3) | (v >> 2)
                    });
                }
                if index & 0x80 != 0 {
                    self.index[kind] = 0x80 | ((index + 1) & 63);
                }
            }
            0xff70 => self.wram = value & 7,
            _ => {}
        }
    }

    pub fn palette(&self, object: bool, attr: u8) -> &Palette {
        &self.decoded[object as usize][usize::from(attr & 7)]
    }
}

#[derive(Default)]
pub(crate) struct Transfer {
    src: u16,
    dst: u16,
    blocks: u8,
    horizontal: bool,
    copying: bool,
}

impl Transfer {
    fn status(&self) -> u8 {
        if self.blocks == 0 {
            return 0xff;
        }
        (self.blocks - 1)
            | if self.horizontal || self.copying {
                0
            } else {
                128
            }
    }
    fn write(&mut self, addr: u16, value: u8, mode: u8) {
        let v = u16::from(value);
        match addr {
            0xff51 => self.src = (self.src & 0xff) | (v << 8),
            0xff52 => self.src = (self.src & 0xff00) | (v & 0xf0),
            0xff53 => self.dst = (self.dst & 0xff) | ((v & 31) << 8),
            0xff54 => self.dst = (self.dst & 0x1f00) | (v & 0xf0),
            _ if self.horizontal && value & 128 == 0 => {
                self.horizontal = false;
                self.copying = false;
            }
            _ => {
                self.blocks = (value & 127) + 1;
                self.horizontal = value & 128 != 0;
                self.copying = !self.horizontal || mode == 0;
            }
        }
    }
    pub fn waiting_for_hblank(&self) -> bool {
        self.horizontal && !self.copying
    }

    pub fn hblank(&mut self) {
        if self.horizontal {
            self.copying = true;
        }
    }
    pub fn skip_hblank(&mut self) {
        if self.horizontal {
            self.copying = false;
        }
    }

    pub fn stalled(&self) -> bool {
        self.copying
    }
    pub fn next(&mut self) -> (u16, usize) {
        let pair = (self.src, usize::from(self.dst));
        self.src = self.src.wrapping_add(1);
        self.dst = (self.dst + 1) & 0x1fff;
        if self.dst == 0 {
            // Do not wrap a block past the end of video RAM onto tile zero.
            // FF55 after overflow is a deterministic choice, not a device result.
            self.blocks = 0;
            self.horizontal = false;
            self.copying = false;
        } else if self.dst & 15 == 0 {
            self.blocks -= 1;
            if self.blocks == 0 {
                self.horizontal = false;
                self.copying = false;
            } else if self.horizontal {
                self.copying = false;
            }
        }
        pair
    }
}

#[cfg(test)]
mod tests {
    use super::Color;
    #[test]
    fn palette_bytes_wrap_and_mode_three_blocks_data_but_advances_index() {
        let mut c = Color::new();
        c.write(0xff68, 0xbf, 0);
        c.write(0xff69, 0, 0);
        assert_eq!(c.read(0xff68, 0), 0xc0);
        c.write(0xff69, 0, 3);
        assert_eq!(c.read(0xff68, 0), 0xc1);
        c.write(0xff69, 0, 0);
        assert_eq!(c.palette(false, 0)[0], [255, 57, 0]);
        assert_eq!(c.palette(true, 0)[0], [255; 3]);
        c.write(0xff68, 63, 0);
        assert_eq!(c.read(0xff69, 3), 255);
        assert_eq!(c.read(0xff69, 0), 0);
        assert_eq!(c.read(0xff68, 0), 127);
    }
}
