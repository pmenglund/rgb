//! GBVM text tiles, variable-width glyphs, frame updates and menu navigation.
use super::{graphics::Far, ui, Cartridge, Error, Stream, Vm, Word};

#[repr(C)]
pub struct Dialog {
    pub options: u8,
    pub drawn: u8,
    pub fast: u8,
    pub font_index: u8,
    pub font_bank: u8,
    pub font: [u8; 8],
    pub scratch: [u8; 32],
    pub fonts: Far,
    pub speed: u8,
    pub fast_joy: u8,
    pub game_time: u8,
    pub(super) modal_held: u8,
    pub(super) modal_override: bool,
    previous_input: u8,
    previous_tile: u8,
    previous_bank: u8,
    tile: u8,
    bank: u8,
    offset: u8,
    cursor: u16,
    reading: bool,
    dest: u16,
    line: u16,
    mask: u8,
    saved: [u8; 5],
}
impl Dialog {
    pub const EMPTY: Self = Self {
        options: 0,
        drawn: 0,
        fast: 0,
        font_index: 0,
        font_bank: 0,
        font: [0; 8],
        scratch: [0; 32],
        fonts: Far {
            bank: 0,
            address: 0,
        },
        speed: 0,
        fast_joy: 0,
        game_time: 0,
        modal_held: 0,
        modal_override: false,
        previous_input: 0,
        previous_tile: 0,
        previous_bank: 0,
        tile: 0,
        bank: 0,
        offset: 0,
        cursor: 0,
        reading: false,
        dest: 0,
        line: 0,
        mask: 0,
        saved: [0; 5],
    };

    fn next_tile(&mut self, color: bool) {
        self.previous_tile = self.tile;
        self.previous_bank = self.bank;
        self.tile = self.tile.wrapping_add(1);
        if self.tile == 0 {
            if color {
                self.bank ^= 1;
            }
            self.tile = if self.bank == 0 { 0xcc } else { 0xc0 };
        }
    }
    fn reset_tile(&mut self, fill: u8, color: bool) {
        if self.offset != 0 {
            self.next_tile(color);
        }
        self.offset = 0;
        self.scratch.fill(fill);
    }
    fn pointer(&self, field: usize) -> Far {
        Far {
            bank: self.font_bank,
            address: u16::from_le_bytes([self.font[field], self.font[field + 1]]),
        }
    }
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.dialog"
    )]
    fn font(&mut self, cart: &mut impl Cartridge, index: u8) -> Result<(), Error> {
        let data = self.fonts.at(3 * u16::from(index)).pointer(cart)?;
        let mut desc = [0; 8];
        for (i, b) in desc.iter_mut().enumerate() {
            *b = data.at(i as u16).byte(cart)?;
        }
        self.font_bank = data.bank;
        self.font = desc;
        Ok(())
    }
}
fn mask(speed: u8) -> u8 {
    [0, 0, 1, 3, 7, 15, 31, 63][usize::from(speed & 7)]
}
fn put(cart: &mut impl Cartridge, bank: u8, address: u16, value: u8) -> Result<(), Error> {
    if cart.write_vram(bank, address, value) {
        Ok(())
    } else {
        Err(Error::UnmappedAddress(address))
    }
}
#[cfg_attr(
    all(feature = "native-sm83", target_arch = "sm83"),
    link_section = ".rgb.dialog"
)]
fn glyph_tile(cart: &mut impl Cartridge, tile: u8, bank: u8, bytes: &[u8]) -> Result<(), Error> {
    let base = if ui::read_lcdc(cart)? & 16 != 0 || tile >= 128 {
        0x8000
    } else {
        0x9000
    };
    let addr = base + 16 * u16::from(tile);
    for (i, &b) in bytes.iter().enumerate() {
        put(cart, bank, addr + i as u16, b)?;
    }
    Ok(())
}
impl Vm {
    pub fn effective_joy(&self, sample: u8) -> u8 {
        if self.dialog.modal_override {
            self.dialog.modal_held
        } else {
            sample
        }
    }
    pub(super) fn end_input_frame(&mut self, sample: u8) {
        self.last_joy = self.effective_joy(sample);
        self.dialog.previous_input = self.last_joy;
        self.dialog.modal_override = false;
    }
    pub fn dialog(&self) -> &Dialog {
        &self.dialog
    }
    pub fn dialog_mut(&mut self) -> &mut Dialog {
        &mut self.dialog
    }
    fn text_byte(&self, index: u16) -> Result<u8, Error> {
        self.ui
            .text
            .get(usize::from(index))
            .copied()
            .ok_or(Error::TextOverflow)
    }
    fn param(&mut self) -> Result<u8, Error> {
        self.dialog.cursor += 1;
        self.text_byte(self.dialog.cursor)
    }
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.dialog"
    )]
    fn text_cell(
        &self,
        cart: &mut impl Cartridge,
        addr: u16,
        tile: u8,
        bank: u8,
    ) -> Result<(), Error> {
        if cart.color_hardware() {
            put(cart, 1, addr, self.graphics.overlay_attribute | (bank << 3))?;
        }
        put(cart, 0, addr, tile)
    }
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.dialog"
    )]
    fn glyph(&mut self, cart: &mut impl Cartridge, ch: u8) -> Result<(), Error> {
        let d = &mut self.dialog;
        let flags = d.font[0];
        let code = if flags & 1 != 0 {
            d.pointer(2).at(u16::from(ch & d.font[1])).byte(cart)?
        } else {
            ch
        };
        let src = d.pointer(6).at(16 * u16::from(code));
        let mut bitmap = [0; 16];
        for (i, v) in bitmap.iter_mut().enumerate() {
            *v = src.at(i as u16).byte(cart)?;
        }
        let color = cart.color_hardware();
        let rtl = self.ui.text_direction != 0;
        let completed = if flags & 2 != 0 {
            let width = d.pointer(4).at(u16::from(code)).byte(cart)?;
            if width > 8 {
                return Err(Error::InvalidGlyphWidth(width));
            }
            let invert = if flags & 4 != 0 { self.ui.text_fill } else { 0 };
            for x in 0..width {
                let pos = d.offset + if rtl { width - 1 - x } else { x };
                let bit = if rtl {
                    1 << (pos & 7)
                } else {
                    128 >> (pos & 7)
                };
                let base = usize::from(pos / 8) * 16;
                for (i, &v) in bitmap.iter().enumerate() {
                    let pixel = (v ^ invert) & (128 >> x);
                    let dest = &mut d.scratch[base + i];
                    *dest = (*dest & !bit) | if pixel != 0 { bit } else { 0 };
                }
            }
            d.offset += width;
            glyph_tile(cart, d.tile, d.bank, &d.scratch[..16])?;
            if d.offset >= 8 {
                d.scratch.copy_within(16..32, 0);
                d.scratch[16..].fill(self.ui.text_fill);
                d.offset -= 8;
                d.next_tile(color);
                if d.offset != 0 {
                    glyph_tile(cart, d.tile, d.bank, &d.scratch[..16])?;
                }
                true
            } else {
                false
            }
        } else {
            if d.offset != 0 {
                d.next_tile(color);
            }
            glyph_tile(cart, d.tile, d.bank, &bitmap)?;
            d.next_tile(color);
            d.offset = 0;
            true
        };
        if completed {
            self.text_cell(
                cart,
                self.dialog.dest,
                self.dialog.previous_tile,
                self.dialog.previous_bank,
            )?;
            self.dialog.dest = self
                .dialog
                .dest
                .wrapping_add(if rtl { u16::MAX } else { 1 });
        }
        if self.dialog.offset != 0 {
            self.text_cell(cart, self.dialog.dest, self.dialog.tile, self.dialog.bank)?;
        }
        Ok(())
    }
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.dialog"
    )]
    fn text_scroll(&mut self, cart: &mut impl Cartridge) -> Result<(), Error> {
        for bank in 0..=u8::from(cart.color_hardware()) {
            for y in 0..self.ui.scroll_height {
                for x in 0..self.ui.scroll_width {
                    let addr = self
                        .ui
                        .scroll_address
                        .wrapping_add(u16::from(y) * 32 + u16::from(x));
                    let v = if y + 1 < self.ui.scroll_height {
                        cart.read_vram(bank, addr + 32)
                            .ok_or(Error::UnmappedAddress(addr + 32))?
                    } else if bank == 1 {
                        self.graphics.overlay_attribute
                    } else {
                        self.ui.scroll_fill
                    };
                    put(cart, bank, addr, v)?;
                }
            }
        }
        Ok(())
    }
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.dialog"
    )]
    fn draw_char(&mut self, cart: &mut impl Cartridge, pressed: u8) -> Result<bool, Error> {
        let color = cart.color_hardware();
        if !self.dialog.reading {
            self.dialog.reading = true;
            self.dialog.cursor = 0;
            self.dialog.mask = mask(self.dialog.speed);
            self.dialog.saved = [
                self.dialog.font_index,
                self.ui.text_fill,
                self.ui.text_direction,
                self.dialog.fast_joy,
                self.dialog.speed,
            ];
            if self.dialog.options & 1 == 0 {
                self.dialog.line = self
                    .ui
                    .render_base
                    .wrapping_add(if self.ui.text_direction == 0 { 33 } else { 50 });
                self.dialog.dest = self.dialog.line;
                self.dialog.reset_tile(self.ui.text_fill, color);
            }
        }
        loop {
            let ch = self.text_byte(self.dialog.cursor)?;
            match ch {
                0 => {
                    self.dialog.reading = false;
                    self.dialog.drawn = 1;
                    let [font, fill, dir, ff, speed] = self.dialog.saved;
                    if font != self.dialog.font_index {
                        self.dialog.font(cart, self.dialog.font_index)?;
                    }
                    self.ui.text_fill = fill;
                    self.ui.text_direction = dir;
                    self.dialog.fast_joy = ff;
                    self.dialog.speed = speed;
                    return Ok(false);
                }
                1 => {
                    self.dialog.speed = self.param()?.wrapping_sub(1) & 7;
                    self.dialog.mask = mask(self.dialog.speed);
                }
                2 => {
                    let font = self.param()?.wrapping_sub(1);
                    let old = self.dialog.font[0];
                    self.dialog.saved[0] = font;
                    self.dialog.font(cart, font)?;
                    if self.dialog.offset != 0 && old & 2 != 0 && self.dialog.font[0] & 2 == 0 {
                        self.dialog.dest = self.dialog.dest.wrapping_add(1);
                    }
                }
                3 | 4 => {
                    let x = self.param()?;
                    let y = self.param()?;
                    if ch == 3 {
                        self.dialog.line = self
                            .ui
                            .render_base
                            .wrapping_add(u16::from(x).wrapping_sub(1))
                            .wrapping_add(u16::from(y).wrapping_sub(1).wrapping_mul(32));
                    } else {
                        let step = |v: u8| i16::from(v as i8) - i16::from((v as i8) > 0);
                        self.dialog.line = self
                            .dialog
                            .dest
                            .wrapping_add((step(x) + 32 * step(y)) as u16);
                    }
                    self.dialog.dest = self.dialog.line;
                    if self.dialog.offset != 0 {
                        self.dialog.reset_tile(self.ui.text_fill, color);
                    }
                }
                6 => {
                    self.dialog.fast = 0;
                    self.dialog.fast_joy = 0;
                    let keys = self.param()?;
                    if self.dialog.speed != 0 {
                        if pressed & keys == 0 {
                            self.dialog.cursor -= 1;
                            self.dialog.mask = 0;
                            return Ok(false);
                        }
                        self.dialog.fast_joy = self.dialog.saved[3];
                    }
                    self.dialog.mask = mask(self.dialog.speed);
                }
                7 => self.ui.text_fill = if self.param()? & 1 != 0 { 0 } else { 255 },
                8 => self.ui.text_direction = u8::from(self.param()? & 1 == 0),
                9 => {}
                10 | 13 => {
                    let bottom = (self
                        .ui
                        .scroll_address
                        .wrapping_add(u16::from(self.ui.scroll_height) * 32)
                        & 0xffe0)
                        .wrapping_sub(1);
                    if ch == 13 && self.dialog.dest.wrapping_add(32) > bottom {
                        self.text_scroll(cart)?;
                    } else {
                        self.dialog.line = self.dialog.line.wrapping_add(32);
                    }
                    self.dialog.dest = self.dialog.line;
                    if self.dialog.offset != 0 {
                        self.dialog.reset_tile(self.ui.text_fill, color);
                    }
                }
                11 => {
                    let color = self.param()?.wrapping_sub(1) & 7;
                    self.graphics.overlay_attribute =
                        (self.graphics.overlay_attribute & !7) | color;
                }
                _ => {
                    let glyph = if ch == 5 { self.param()? } else { ch };
                    self.glyph(cart, glyph)?;
                    self.dialog.cursor += 1;
                    return Ok(true);
                }
            }
            self.dialog.cursor += 1;
        }
    }
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        inline(never),
        link_section = ".rgb.dialog"
    )]
    fn ui_frame(&mut self, cart: &mut impl Cartridge, pressed: u8) -> Result<(), Error> {
        let moving = self.ui.x != self.ui.dest_x || self.ui.y != self.ui.dest_y;
        if moving {
            if self.dialog.game_time & mask(self.ui.speed) == 0 {
                let step = if self.ui.speed == 0 { 2 } else { 1 };
                let advance = |v: u8, target: u8| match v.cmp(&target) {
                    core::cmp::Ordering::Less => v.wrapping_add(step),
                    core::cmp::Ordering::Greater => v.wrapping_sub(step),
                    core::cmp::Ordering::Equal => v,
                };
                self.ui.y = advance(self.ui.y, self.ui.dest_y);
                self.ui.x = advance(self.ui.x, self.ui.dest_x);
            }
        } else if self.dialog.drawn == 0 {
            if self.dialog.fast_joy != 0 && pressed & 48 != 0 {
                self.dialog.fast = 1;
            } else if self.dialog.game_time & self.dialog.mask != 0 {
                return Ok(());
            }
            loop {
                let sounded = self.draw_char(cart, pressed)?;
                if self.dialog.drawn != 0 || (self.dialog.fast == 0 && self.dialog.speed != 0) {
                    if sounded && self.ui.sound_bank != 255 {
                        self.text_sound(cart)?;
                    }
                    break;
                }
            }
        }
        Ok(())
    }
    pub fn update_ui(&mut self, cart: &mut impl Cartridge, pressed: u8) -> Result<(), Error> {
        #[cfg(all(feature = "native-sm83", target_arch = "sm83"))]
        {
            let banks = cart.code_banks().ok_or(Error::UnavailableMapper)?;
            unsafe {
                banks.run(9, || self.ui_frame(cart, pressed))?;
            }
        }
        #[cfg(not(all(feature = "native-sm83", target_arch = "sm83")))]
        self.ui_frame(cart, pressed)?;
        self.dialog.game_time = self.dialog.game_time.wrapping_add(1);
        Ok(())
    }
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.dialog"
    )]
    fn wait_needed(&self, flags: u8, pressed: u8) -> bool {
        (flags & 1 != 0 && (self.ui.x != self.ui.dest_x || self.ui.y != self.ui.dest_y))
            || (flags & 2 != 0 && self.dialog.drawn == 0)
            || (flags & 4 != 0 && pressed & 16 == 0)
            || (flags & 8 != 0 && pressed & 32 == 0)
            || (flags & 16 != 0 && pressed == 0)
    }
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.dialog"
    )]
    fn modal_frame(&mut self, cart: &mut impl Cartridge, pressed: u8) -> Result<(), Error> {
        self.ui_frame(cart, pressed)?;
        self.dialog.game_time = self.dialog.game_time.wrapping_add(1);
        if cart.wait_vblank() {
            Ok(())
        } else {
            Err(Error::MissingFrameClock)
        }
    }
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.dialog"
    )]
    fn modal_keys(&mut self, cart: &mut impl Cartridge, held: &mut u8) -> Result<u8, Error> {
        let next = cart.modal_input().ok_or(Error::UnmappedAddress(0xff00))?;
        let pressed = next & !*held;
        self.last_joy = *held;
        self.dialog.previous_input = *held;
        self.dialog.modal_held = next;
        self.dialog.modal_override = true;
        *held = next;
        Ok(pressed)
    }
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.dialog"
    )]
    fn menu(
        &mut self,
        s: &mut Stream<'_, impl Cartridge>,
        mut held: u8,
        count: u8,
        flags: u8,
        start: u8,
    ) -> Result<u8, Error> {
        let table = Far {
            bank: s.bank,
            address: s.address,
        };
        s.address = s.address.wrapping_add(6 * u16::from(count));
        if count == 0 {
            return Ok(0);
        }
        let mut index = if flags & 4 != 0 {
            start.clamp(1, count)
        } else {
            1
        };
        loop {
            let item = table.at(6 * u16::from(index - 1));
            let x = item.byte(s.cart)?;
            let y = item.at(1).byte(s.cart)?;
            let addr = ui::map_address(ui::read_lcdc(s.cart)?, true)
                + 32 * u16::from(y & 31)
                + u16::from(x & 31);
            self.text_cell(s.cart, addr, 0xcb, 0)?;
            loop {
                let keys = self.modal_keys(s.cart, &mut held)?;
                self.modal_frame(s.cart, keys)?;
                let next = if keys & 4 != 0 {
                    4
                } else if keys & 8 != 0 {
                    5
                } else if keys & 2 != 0 {
                    2
                } else if keys & 1 != 0 {
                    3
                } else if keys & 16 != 0 {
                    return Ok(if index == count && flags & 1 != 0 {
                        0
                    } else {
                        index
                    });
                } else if keys & 32 != 0 && flags & 2 != 0 {
                    return Ok(0);
                } else {
                    continue;
                };
                let n = item.at(next).byte(s.cart)?;
                if n == 0 {
                    continue;
                }
                if n > count {
                    return Err(Error::InvalidMenuIndex(n));
                }
                self.text_cell(s.cart, addr, 0xc4, 0)?;
                index = n;
                break;
            }
        }
    }
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        inline(never),
        link_section = ".rgb.dialog"
    )]
    fn dialog_banked(
        &mut self,
        op: u8,
        s: &mut Stream<'_, impl Cartridge>,
        mut held: u8,
    ) -> Result<(Option<(Word, u16)>, bool), Error> {
        match op {
            0x41 => {
                let start = s.byte()?;
                self.dialog.options = s.byte()?;
                self.dialog.drawn = 0;
                self.dialog.fast = 0;
                self.last_joy = held;
                let color = s.cart.color_hardware();
                if start < 52 || (color && start < 116) {
                    let bank = u8::from(start >= 52);
                    let tile = if bank == 0 {
                        0xcc + start
                    } else {
                        0xc0 + (start - 52)
                    };
                    self.dialog.tile = tile;
                    self.dialog.previous_tile = tile;
                    self.dialog.bank = bank;
                    self.dialog.previous_bank = bank;
                    self.dialog.offset = 0;
                    self.dialog.scratch.fill(self.ui.text_fill);
                }
            }
            0x44 => {
                let flags = s.byte()?;
                if s.byte()? == 0 {
                    return Ok((
                        None,
                        self.wait_needed(flags, held & !self.dialog.previous_input),
                    ));
                }
                let mut pressed = self.modal_keys(s.cart, &mut held)?;
                while self.wait_needed(flags, pressed) {
                    self.modal_frame(s.cart, pressed)?;
                    pressed = self.modal_keys(s.cart, &mut held)?;
                }
            }
            0x48 => {
                let count = s.byte()?;
                let flags = s.byte()?;
                let dest = self.variable(s.word()? as i16)?;
                let start = (self.read_word(dest) as i16).clamp(1, i16::from(count.max(1))) as u8;
                let selected = self.menu(s, held, count, flags, start)?;
                return Ok((Some((dest, u16::from(selected))), false));
            }
            0x4b => {
                let index = s.byte()?;
                self.dialog.font(s.cart, index)?;
                self.dialog.font_index = index;
            }
            _ => return Err(Error::UnsupportedOpcode(op)),
        }
        Ok((None, false))
    }
    pub(super) fn dialog_step(
        &mut self,
        op: u8,
        s: &mut Stream<'_, impl Cartridge>,
        joy: u8,
    ) -> Result<(Option<(Word, u16)>, bool), Error> {
        #[cfg(all(feature = "native-sm83", target_arch = "sm83"))]
        {
            let banks = s.cart.code_banks().ok_or(Error::UnavailableMapper)?;
            unsafe { banks.run(9, || self.dialog_banked(op, s, joy)) }
        }
        #[cfg(not(all(feature = "native-sm83", target_arch = "sm83")))]
        self.dialog_banked(op, s, joy)
    }
}
