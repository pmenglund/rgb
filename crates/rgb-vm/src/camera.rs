//! Camera position, parallax viewports and incremental scene-map scrolling.
use super::{ui, Cartridge, Error, Stream, Vm};

#[repr(C, packed)]
pub struct Camera {
    pub position: [u16; 2],
    pub clamp: [u16; 2],
    pub settings: u8,
    pub scroll: [i16; 2],
    pub min: [u16; 2],
    pub max: [u16; 2],
    pub offset: [i8; 2],
    pub pending_column: [u8; 3],
    pub pending_row: [u8; 3],
    pub rows: [[u8; 6]; 3],
    pub parallax: bool,
    pub height: u8,
    pub follow_offset: [i8; 2],
    pub deadzone: [i8; 2],
}
impl Camera {
    pub const EMPTY: Self = Self {
        position: [0; 2],
        clamp: [0; 2],
        settings: 0,
        scroll: [0; 2],
        min: [0; 2],
        max: [0; 2],
        offset: [0; 2],
        pending_column: [0; 3],
        pending_row: [0; 3],
        rows: [[0; 6]; 3],
        parallax: false,
        height: 0,
        follow_offset: [0; 2],
        deadzone: [0; 2],
    };
}
impl Vm {
    pub fn camera(&self) -> &Camera {
        &self.camera
    }
    pub fn camera_mut(&mut self) -> &mut Camera {
        &mut self.camera
    }

    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.world"
    )]
    fn scene_tiles(
        &self,
        cart: &mut impl Cartridge,
        x: u8,
        y: u8,
        w: u8,
        h: u8,
        full_row: bool,
    ) -> Result<(), Error> {
        let base = ui::map_address(ui::read_lcdc(cart)?, false);
        for bank in 0..=u8::from(cart.color_hardware()) {
            let map = if bank == 1 {
                self.graphics.attributes
            } else {
                self.graphics.tilemap
            };
            let width = if full_row && bank == 0 {
                w.min(self.graphics.width)
            } else {
                w
            };
            for j in 0..h {
                for i in 0..width {
                    let xx = x.wrapping_add(i);
                    let yy = y.wrapping_add(j);
                    let source = (u16::from(y) + u16::from(j))
                        .wrapping_mul(u16::from(self.graphics.width))
                        .wrapping_add(u16::from(x) + u16::from(i));
                    let v = map.at(source).byte(cart)?;
                    let dest = base + u16::from(yy & 31) * 32 + u16::from(xx & 31);
                    if !cart.write_vram(bank, dest, v) {
                        return Err(Error::UnmappedAddress(dest));
                    }
                }
            }
        }
        Ok(())
    }
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.world"
    )]
    fn pending(
        &mut self,
        cart: &mut impl Cartridge,
        column: bool,
        flush: bool,
    ) -> Result<(), Error> {
        loop {
            let [x, y, left] = if column {
                self.camera.pending_column
            } else {
                self.camera.pending_row
            };
            if left == 0 {
                return Ok(());
            }
            let count = left.min(11);
            let (w, h) = if column { (1, count) } else { (count, 1) };
            self.scene_tiles(cart, x, y, w, h, false)?;
            if column {
                self.camera.pending_column = [x, y.wrapping_add(count), left - count];
            } else {
                self.camera.pending_row = [x.wrapping_add(count), y, left - count];
            }
            if !flush {
                return Ok(());
            }
        }
    }

    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.world"
    )]
    fn visible_actors(
        &mut self,
        cart: &mut impl Cartridge,
        x: u8,
        y: u8,
        col: bool,
    ) -> Result<(), Error> {
        let mut actor = self.actor_at(self.world.heads[1]);
        while let Some(i) = actor {
            let a = &self.actors[i];
            actor = self.actor_at(a.next);
            let (ax, ay) = ((a.x >> 8) as u8, (a.y >> 8) as u8);
            let visible = if col {
                ax == x && ay >= y && ay < y.wrapping_add(21)
            } else {
                ay == y && ax >= x && ax < x.wrapping_add(23)
            };
            if visible && a.flags & (32 | 64) == 0 {
                #[cfg(all(feature = "native-sm83", target_arch = "sm83"))]
                {
                    let banks = cart.code_banks().ok_or(Error::UnavailableMapper)?;
                    unsafe {
                        banks.run(4, || self.actor_lifecycle(i, 0x31))?;
                    }
                }
                #[cfg(not(all(feature = "native-sm83", target_arch = "sm83")))]
                {
                    let _ = &cart;
                    self.actor_lifecycle(i, 0x31)?;
                }
            }
        }
        Ok(())
    }
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.world"
    )]
    fn repaint(
        &mut self,
        cart: &mut impl Cartridge,
        sx: i16,
        sy: i16,
        offset: i16,
        rows: u8,
    ) -> Result<(), Error> {
        self.camera.pending_column[2] = 0;
        self.camera.pending_row[2] = 0;
        let x = ((sx >> 3) as u8).saturating_sub(1);
        let mut y = (i16::from((sy >> 3) as u8) + offset).max(0) as u8;
        for _ in 0..rows {
            if y == self.camera.height {
                break;
            }
            self.scene_tiles(cart, x, y, 23, 1, true)?;
            self.visible_actors(cart, x, y, false)?;
            y = y.wrapping_add(1);
        }
        Ok(())
    }

    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.world"
    )]
    fn scroll(&mut self, cart: &mut impl Cartridge) -> Result<(), Error> {
        let mut delta = [0i16; 2];
        let mut tile = [0u8; 2];
        for a in 0..2 {
            let px = (self.camera.position[a] >> 5) as i16 - [80, 72][a];
            let pos = if px < 0 || (px as u16) < self.camera.min[a] {
                self.camera.min[a]
            } else {
                (px as u16).min(self.camera.max[a])
            } as i16;
            tile[a] = (pos >> 3) as u8;
            delta[a] = i16::from(tile[a]) - i16::from((self.camera.scroll[a] >> 3) as u8);
            self.camera.scroll[a] = pos;
            self.world.scroll[a] = pos.wrapping_add(i16::from(self.camera.offset[a]));
        }
        let [sx, sy] = self.world.scroll;
        for i in 0..3 {
            let [_, next, shift, start, height, _] = self.camera.rows[i];
            if next != 0 {
                let shift = shift as i8;
                let shifted = if shift == 127 {
                    0
                } else if shift < 0 {
                    (sx as u16).wrapping_shl(u32::from(shift.unsigned_abs()))
                } else {
                    (sx as u16).wrapping_shr(shift as u32)
                };
                self.camera.rows[i][5] = shifted as u8;
                let col = (shifted >> 3) as u8;
                match delta[0] {
                    1 => self.scene_tiles(cart, col.wrapping_add(21), start, 1, height, false)?,
                    -1 => self.scene_tiles(cart, col.saturating_sub(1), start, 1, height, false)?,
                    0 => {}
                    _ => self.repaint(cart, shifted as i16, 0, i16::from(start), height)?,
                }
                continue;
            }
            self.camera.rows[i][5] = sx as u8;
            let full_y = tile[1].saturating_sub(1);
            let left = tile[0].saturating_sub(1);
            let top = full_y.max(start);
            let row_offset = if self.camera.parallax {
                i16::from(start)
            } else {
                -1
            };
            match delta[0] {
                1 | -1 => {
                    let x = if delta[0] == 1 {
                        tile[0].wrapping_add(21)
                    } else {
                        left
                    };
                    self.pending(cart, true, true)?;
                    self.camera.pending_column =
                        [x, top, 21.min(self.camera.height.wrapping_sub(top))];
                    self.visible_actors(cart, x, full_y, true)?;
                }
                0 => self.pending(cart, true, false)?,
                _ => return self.repaint(cart, sx, sy, row_offset, 21),
            }
            match delta[1] {
                1 | -1 => {
                    let y = if delta[1] == 1 {
                        tile[1].wrapping_add(19)
                    } else {
                        top
                    };
                    self.pending(cart, false, true)?;
                    if y < self.camera.height {
                        self.camera.pending_row = [left, y, 23];
                    }
                    self.visible_actors(cart, left, y, false)?;
                }
                0 => self.pending(cart, false, false)?,
                _ => return self.repaint(cart, sx, sy, row_offset, 21),
            }
            break;
        }
        Ok(())
    }

    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        inline(never),
        link_section = ".rgb.world"
    )]
    fn camera_banked(&mut self, op: u8, s: &mut Stream<'_, impl Cartridge>) -> Result<bool, Error> {
        let (lock, speed) = if op == 0x70 {
            (s.byte()?, s.byte()?)
        } else {
            (0, 0)
        };
        let p = self.span(s.word()? as i16, 2)?;
        let goal = [self.read_word(p), self.read_word(p.offset(1))];
        self.camera.settings &= !3;
        if op == 0x71 {
            self.camera.position = goal;
            self.camera.clamp = goal;
            self.scroll(s.cart)?;
            return Ok(false);
        }
        let position = self.camera.position;
        if position == goal {
            self.camera.settings = lock;
            self.camera.clamp = goal;
            return Ok(false);
        }
        let mut arrived = [false; 2];
        for a in 0..2 {
            let from = self.camera.position[a];
            if from == goal[a] {
                continue;
            }
            let next = if from < goal[a] {
                from.wrapping_add(u16::from(speed)).min(goal[a])
            } else {
                from.wrapping_sub(u16::from(speed)).max(goal[a])
            };
            self.camera.position[a] = next;
            arrived[a] = next == goal[a];
        }
        Ok(!(arrived[0] && arrived[1]))
    }
    pub(super) fn camera_step(
        &mut self,
        op: u8,
        s: &mut Stream<'_, impl Cartridge>,
    ) -> Result<bool, Error> {
        #[cfg(all(feature = "native-sm83", target_arch = "sm83"))]
        {
            let banks = s.cart.code_banks().ok_or(Error::UnavailableMapper)?;
            unsafe { banks.run(8, || self.camera_banked(op, s)) }
        }
        #[cfg(not(all(feature = "native-sm83", target_arch = "sm83")))]
        self.camera_banked(op, s)
    }
}
