//! Banked GB Studio tilesets, sprite sheets and window tile maps.
use super::{ui, Cartridge, Error, RomAddress, Stream, Vm, Word};

#[derive(Clone, Copy, Default)]
pub struct Far {
    pub bank: u8,
    pub address: u16,
}
impl Far {
    pub(super) fn at(self, offset: u16) -> Self {
        Self {
            address: self.address.wrapping_add(offset),
            ..self
        }
    }
    pub(super) fn byte(self, cart: &mut impl Cartridge) -> Result<u8, Error> {
        RomAddress::new(self.bank, self.address)
            .and_then(|a| cart.read_rom(a))
            .ok_or(Error::MissingByte {
                bank: self.bank,
                address: self.address,
            })
    }
    pub(super) fn word(self, cart: &mut impl Cartridge) -> Result<u16, Error> {
        Ok(u16::from_le_bytes([
            self.byte(cart)?,
            self.at(1).byte(cart)?,
        ]))
    }
    pub(super) fn pointer(self, cart: &mut impl Cartridge) -> Result<Self, Error> {
        Ok(Self {
            bank: self.byte(cart)?,
            address: self.at(1).word(cart)?,
        })
    }
    pub(super) fn from_bytes([bank, lo, hi]: [u8; 3]) -> Self {
        Self {
            bank,
            address: u16::from_le_bytes([lo, hi]),
        }
    }
    pub(super) fn bytes(self) -> [u8; 3] {
        let [lo, hi] = self.address.to_le_bytes();
        [self.bank, lo, hi]
    }
}

#[derive(Clone, Copy)]
pub struct Graphics {
    pub tilemap: Far,
    pub attributes: Far,
    pub width: u8,
    pub logo: bool,
    pub allocated_sprite_tiles: u8,
    pub emote_actor: u8,
    pub emote_timer: u8,
    pub overlay_attribute: u8,
}
impl Graphics {
    pub(super) const EMPTY: Self = Self {
        tilemap: Far {
            bank: 0,
            address: 0,
        },
        attributes: Far {
            bank: 0,
            address: 0,
        },
        width: 0,
        logo: false,
        allocated_sprite_tiles: 0,
        emote_actor: 0,
        emote_timer: 0,
        overlay_attribute: 0,
    };
}

fn vwrite(cart: &mut impl Cartridge, bank: u8, addr: u16, value: u8) -> Result<(), Error> {
    if cart.write_vram(bank, addr, value) {
        Ok(())
    } else {
        Err(Error::UnmappedAddress(addr))
    }
}
fn count8(n: u8) -> u16 {
    if n == 0 {
        256
    } else {
        u16::from(n)
    }
}

#[cfg_attr(
    all(feature = "native-sm83", target_arch = "sm83"),
    link_section = ".rgb.video"
)]
fn tiles(
    cart: &mut impl Cartridge,
    src: Far,
    bank: u8,
    first: u8,
    count: u8,
    sprites: bool,
) -> Result<(), Error> {
    let unsigned = sprites || ui::read_lcdc(cart)? & 16 != 0;
    for i in 0..count8(count) {
        let tile = first.wrapping_add(i as u8);
        let dst = if unsigned {
            0x8000 + 16 * u16::from(tile)
        } else {
            0x9000u16.wrapping_add((i16::from(tile as i8) * 16) as u16)
        };
        for b in 0..16 {
            let v = src.at(i * 16 + b).byte(cart)?;
            vwrite(cart, bank, dst + b, v)?;
        }
    }
    Ok(())
}

#[cfg_attr(
    all(feature = "native-sm83", target_arch = "sm83"),
    link_section = ".rgb.video"
)]
fn load_tiles(
    cart: &mut impl Cartridge,
    asset: Far,
    offset: u16,
    base: u8,
    sprites: bool,
) -> Result<(), Error> {
    for vbank in 0..=u8::from(cart.color_hardware()) {
        let data = asset.at(offset + u16::from(vbank) * 3).pointer(cart)?;
        let absent = match (sprites, vbank) {
            (true, 0) => data.bank == 0 && data.address == 0,
            (true, _) => data.address == 0,
            (false, 0) => false,
            (false, _) => data.bank == 0,
        };
        if !absent {
            let count = data.byte(cart)?;
            if !sprites || count != 0 {
                tiles(cart, data.at(2), vbank, base, count, sprites)?;
            }
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct Rect {
    x: u8,
    y: u8,
    w: u8,
    h: u8,
}
impl Rect {
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.video"
    )]
    fn decode(stream: &mut Stream<'_, impl Cartridge>) -> Result<Self, Error> {
        let h = stream.byte()?;
        let w = stream.byte()?;
        let y = stream.byte()?;
        let x = stream.byte()?;
        Ok(Self { x, y, w, h })
    }
    fn target(self, base: u16, x: u16, y: u16) -> u16 {
        base + (u16::from(self.y).wrapping_add(y) & 31) * 32
            + (u16::from(self.x).wrapping_add(x) & 31)
    }
}

#[cfg_attr(
    all(feature = "native-sm83", target_arch = "sm83"),
    link_section = ".rgb.video"
)]
fn blit(
    cart: &mut impl Cartridge,
    rect: Rect,
    source: Far,
    stride: u8,
    vbank: u8,
    offset: u8,
) -> Result<(), Error> {
    let base = ui::map_address(ui::read_lcdc(cart)?, true);
    for y in 0..count8(rect.h) {
        for x in 0..count8(rect.w) {
            let value = source
                .at(y.wrapping_mul(u16::from(stride)).wrapping_add(x))
                .byte(cart)?;
            vwrite(
                cart,
                vbank,
                rect.target(base, x, y),
                value.wrapping_add(offset),
            )?;
        }
    }
    Ok(())
}

impl Vm {
    pub fn graphics_mut(&mut self) -> &mut Graphics {
        &mut self.graphics
    }

    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.video"
    )]
    fn window_rect(
        &mut self,
        cart: &mut impl Cartridge,
        op: u8,
        rect: Rect,
        color: u8,
        options: u8,
    ) -> Result<(), Error> {
        let base = ui::map_address(ui::read_lcdc(cart)?, true);
        let fill = if color != 0 { 0xc9 } else { 0xca };
        let frame = options & 1 != 0;
        if op != 0x4d {
            self.ui.text_fill = if color != 0 { 0 } else { 255 };
        }
        for y in 0..u16::from(rect.h) {
            let w = if op == 0x4d {
                count8(rect.w)
            } else {
                u16::from(rect.w)
            };
            for x in 0..w {
                let addr = if frame || op == 0x4d {
                    base + (u16::from(rect.y) + y) * 32 + u16::from(rect.x) + x
                } else {
                    rect.target(base, x, y)
                };
                for bank in 0..=u8::from(cart.color_hardware()) {
                    let value = if op == 0x4d && y + 1 < u16::from(rect.h) {
                        cart.read_vram(bank, addr + 32)
                            .ok_or(Error::UnmappedAddress(addr + 32))?
                    } else if bank == 1 {
                        self.graphics.overlay_attribute
                    } else if frame {
                        let row = if y == 0 {
                            0
                        } else if y + 1 == u16::from(rect.h) {
                            6
                        } else {
                            3
                        };
                        0xc0 + row
                            + if x == 0 {
                                0
                            } else if x + 1 == w {
                                2
                            } else {
                                1
                            }
                    } else {
                        fill
                    };
                    vwrite(cart, bank, addr, value)?;
                }
            }
        }
        if options & 2 != 0 {
            let inset = u8::from(frame);
            self.ui.scroll_address = base
                + u16::from(rect.y.wrapping_add(inset)) * 32
                + u16::from(rect.x.wrapping_add(inset));
            self.ui.scroll_width = rect.w.wrapping_sub(2 * inset);
            self.ui.scroll_height = rect.h.wrapping_sub(2 * inset);
            self.ui.scroll_fill = fill;
        }
        Ok(())
    }

    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.video"
    )]
    fn animations(
        &mut self,
        cart: &mut impl Cartridge,
        id: usize,
        sheet: Far,
        set: u16,
    ) -> Result<(), Error> {
        let start = sheet.at(5).word(cart)?;
        let lookup = sheet.at(7).word(cart)?;
        let base = Far {
            bank: sheet.bank,
            address: lookup.wrapping_add(set.wrapping_mul(2)),
        }
        .word(cart)?;
        let data = Far {
            bank: sheet.bank,
            address: start.wrapping_add(base.wrapping_mul(2)),
        };
        let mut ranges = [[0; 2]; 8];
        for (i, range) in ranges.iter_mut().enumerate() {
            *range = data.at(i as u16 * 2).word(cart)?.to_le_bytes();
        }
        self.actors[id].animations = ranges;
        self.actors[id].animate(self.actors[id].animation)
    }

    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.video"
    )]
    fn sheet(&mut self, cart: &mut impl Cartridge, id: usize, sheet: Far) -> Result<(), Error> {
        load_tiles(cart, sheet, 17, self.actors[id].base_tile, true)?;
        self.actors[id].sprite = sheet.bytes();
        self.animations(cart, id, sheet, 0)?;
        let mut bounds = [0; 4];
        for (i, b) in bounds.iter_mut().enumerate() {
            *b = sheet.at(9 + i as u16 * 2).word(cart)? as i16;
        }
        self.actors[id].bounds = bounds;
        Ok(())
    }

    #[cfg_attr(all(feature = "native-sm83", target_arch = "sm83"), inline(never))]
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.video"
    )]
    fn video_banked(
        &mut self,
        op: u8,
        s: &mut Stream<'_, impl Cartridge>,
    ) -> Result<(Option<(Word, u16)>, bool), Error> {
        let mut write = None;
        match op {
            0x36 | 0x38 => {
                let address = s.word()?;
                let bank = s.byte()?;
                let id = self.actor_id(self.variable(s.word()? as i16)?)?;
                let asset = Far { bank, address };
                if op == 0x38 {
                    self.sheet(s.cart, id, asset)?;
                } else {
                    if self.thread_flags() == 0 {
                        tiles(
                            s.cart,
                            asset,
                            0,
                            self.graphics.allocated_sprite_tiles,
                            4,
                            true,
                        )?;
                        self.set_thread_flags(1);
                        self.graphics.emote_actor = id as u8 + 1;
                        self.graphics.emote_timer = 1;
                    }
                    if self.graphics.emote_timer == 60 {
                        self.set_thread_flags(0);
                        self.graphics.emote_actor = 0;
                    } else {
                        self.graphics.emote_timer = self.graphics.emote_timer.wrapping_add(1);
                        return Ok((None, true));
                    }
                }
            }
            0x39 => {
                let n = s.byte()?;
                let tile = s.byte()?;
                let address = s.word()?;
                let bank = s.byte()?;
                let target = s.byte()?;
                let id = self.actor_id(self.variable(s.word()? as i16)?)?;
                tiles(
                    s.cart,
                    Far { bank, address }.at(2 + 16 * u16::from(tile)),
                    0,
                    self.actors[id].base_tile.wrapping_add(target),
                    n,
                    true,
                )?;
            }
            0x84 | 0x87 => {
                let arg = s.word()?;
                let id = self.actor_id(self.variable(s.word()? as i16)?)?;
                if op == 0x84 {
                    self.animations(s.cart, id, Far::from_bytes(self.actors[id].sprite), arg)?;
                } else {
                    let ptr = self.span(arg as i16, 2)?;
                    self.sheet(
                        s.cart,
                        id,
                        Far {
                            bank: self.read_word(ptr) as u8,
                            address: self.read_word(ptr.offset(1)),
                        },
                    )?;
                }
            }
            0x46 | 0x47 | 0x4d => {
                let options = if op == 0x4d { 0 } else { s.byte()? };
                let color = s.byte()?;
                if op == 0x46 {
                    let y = s.byte()?;
                    let x = s.byte()?;
                    if x < 20 && y < 18 {
                        self.window_rect(
                            s.cart,
                            op,
                            Rect {
                                x: 0,
                                y: 0,
                                w: 20 - x,
                                h: 18 - y,
                            },
                            color,
                            options,
                        )?;
                    }
                    self.ui.x = x << 3;
                    self.ui.dest_x = x << 3;
                    self.ui.y = y << 3;
                    self.ui.dest_y = y << 3;
                } else {
                    let rect = Rect::decode(s)?;
                    self.window_rect(s.cart, op, rect, color, options)?;
                }
            }
            0x4c | 0x4f => {
                let (rect, sx, sy) = if op == 0x4c {
                    let p = self.span(s.word()? as i16, 6)?;
                    let arg = |i| self.read_word(p.offset(i)) as u8;
                    (
                        Rect {
                            x: arg(0),
                            y: arg(1),
                            w: arg(2),
                            h: arg(3),
                        },
                        arg(4),
                        arg(5),
                    )
                } else {
                    let sy = s.byte()?;
                    let sx = s.byte()?;
                    (Rect::decode(s)?, sx, sy)
                };
                let off = u16::from(sy) * u16::from(self.graphics.width) + u16::from(sx);
                if s.cart.color_hardware() {
                    blit(
                        s.cart,
                        rect,
                        self.graphics.attributes.at(off),
                        self.graphics.width,
                        1,
                        0,
                    )?;
                }
                blit(
                    s.cart,
                    rect,
                    self.graphics.tilemap.at(off),
                    self.graphics.width,
                    0,
                    0,
                )?;
            }
            0x50 | 0x56 => {
                let address = s.word()?;
                let bank = s.byte()?;
                let asset = Far { bank, address };
                if op == 0x50 {
                    let v = self.read_word(self.variable(s.word()? as i16)?) as u8;
                    load_tiles(s.cart, asset, 2, v, false)?;
                } else {
                    let y = self.read_word(self.variable(s.word()? as i16)?) as u8;
                    let x = self.read_word(self.variable(s.word()? as i16)?) as u8;
                    let base = self.read_word(self.variable(s.word()? as i16)?) as u8;
                    let rect = Rect {
                        x,
                        y,
                        w: asset.byte(s.cart)?,
                        h: asset.at(1).byte(s.cart)?,
                    };
                    if s.cart.color_hardware() {
                        let attr = asset.at(11).pointer(s.cart)?;
                        if attr.bank != 0 {
                            blit(s.cart, rect, attr, rect.w, 1, 0)?;
                        }
                    }
                    let ptr = asset.at(8).pointer(s.cart)?;
                    blit(s.cart, rect, ptr, rect.w, 0, base)?;
                }
            }
            0x5a => {
                let y = self.read_word(self.variable(s.word()? as i16)?) as u8;
                let x = self.read_word(self.variable(s.word()? as i16)?) as u8;
                let dest = self.variable(s.word()? as i16)?;
                let off = u16::from(y) * u16::from(self.graphics.width) + u16::from(x);
                let lo = self.graphics.tilemap.at(off).byte(s.cart)?;
                let hi = if s.cart.color_hardware() {
                    self.graphics.attributes.at(off).byte(s.cart)?
                } else {
                    0
                };
                write = Some((dest, u16::from_le_bytes([lo, hi])));
            }
            0x5b | 0x5e => {
                let n = if op == 0x5b { s.byte()? } else { 1 };
                let mut start = self.read_word(self.variable(s.word()? as i16)?);
                let address = s.word()?;
                let bank = s.byte()?;
                let mut logo_addr = None;
                let (tile, vbank) = if op == 0x5b {
                    let v = self.read_word(self.variable(s.word()? as i16)?);
                    (v as u8, u8::from(s.cart.color_hardware() && v & 0x800 != 0))
                } else {
                    let y = s.byte()?;
                    let x = s.byte()?;
                    let off = u16::from(y) * u16::from(self.graphics.width) + u16::from(x);
                    let tile = self.graphics.tilemap.at(off).byte(s.cart)?;
                    if self.graphics.logo {
                        let base: u16 = if tile >= 128 || y > 9 { 0x8000 } else { 0x9000 };
                        logo_addr = Some(base + 16 * u16::from(tile));
                        (tile, 0)
                    } else {
                        start = u16::from(start as u8);
                        let attr = if s.cart.color_hardware() {
                            self.graphics.attributes.at(off).byte(s.cart)?
                        } else {
                            0
                        };
                        (tile, (attr >> 3) & 1)
                    }
                };
                let src = Far { bank, address }.at(2u16.wrapping_add(start.wrapping_mul(16)));
                if let Some(addr) = logo_addr {
                    for i in 0..16 {
                        let v = src.at(i).byte(s.cart)?;
                        vwrite(s.cart, 0, addr + i, v)?;
                    }
                } else {
                    tiles(s.cart, src, vbank, tile, n, false)?;
                }
            }
            _ => return Err(Error::UnsupportedOpcode(op)),
        }
        Ok((write, false))
    }

    pub(super) fn video_step(
        &mut self,
        op: u8,
        s: &mut Stream<'_, impl Cartridge>,
    ) -> Result<(Option<(Word, u16)>, bool), Error> {
        #[cfg(all(feature = "native-sm83", target_arch = "sm83"))]
        {
            let banks = s.cart.code_banks().ok_or(Error::UnavailableMapper)?;
            unsafe { banks.run(6, || self.video_banked(op, s)) }
        }
        #[cfg(not(all(feature = "native-sm83", target_arch = "sm83")))]
        self.video_banked(op, s)
    }
}
