//! Subpixel actor movement and directional tile collision from GBVM.
use super::{Cartridge, Error, RomAddress, Stream, Vm, Word};

#[derive(Clone, Copy, Default)]
pub struct CollisionMap {
    pub width: u8,
    pub height: u8,
    pub bank: u8,
    pub address: u16,
}

#[derive(Clone, Copy)]
pub struct World {
    pub collision: CollisionMap,
    pub scroll: [i16; 2],
    pub(super) heads: [u16; 2],
}

impl World {
    pub(super) const EMPTY: Self = Self {
        collision: CollisionMap {
            width: 0,
            height: 0,
            bank: 0,
            address: 0,
        },
        scroll: [0; 2],
        heads: [0; 2],
    };
}

fn advance(pos: u16, goal: u16, speed: u8) -> u16 {
    match pos.cmp(&goal) {
        core::cmp::Ordering::Less => pos.wrapping_add(u16::from(speed)).min(goal),
        core::cmp::Ordering::Greater => pos.wrapping_sub(u16::from(speed)).max(goal),
        core::cmp::Ordering::Equal => pos,
    }
}

impl CollisionMap {
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.motion"
    )]
    fn tile(&self, cart: &mut impl Cartridge, x: u8, y: u8) -> Result<u8, Error> {
        if x >= self.width || y >= self.height {
            return Ok(15);
        }
        let address = self
            .address
            .wrapping_add(u16::from(y) * u16::from(self.width) + u16::from(x));
        RomAddress::new(self.bank, address)
            .and_then(|a| cart.read_rom(a))
            .ok_or(Error::MissingByte {
                bank: self.bank,
                address,
            })
    }

    // Scan the leading edge in the direction of travel, including both endpoints.
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.motion"
    )]
    fn limit(
        &self,
        cart: &mut impl Cartridge,
        axis: usize,
        pos: [u16; 2],
        bounds: [i16; 4],
        goal: u16,
    ) -> Result<u16, Error> {
        let start = pos[axis];
        if start == goal {
            return Ok(goal);
        }
        let backward = start > goal;
        let edge = bounds[axis * 2 + usize::from(!backward)] as u16;
        let from = (start.wrapping_add(edge) >> 8) as u8;
        let mut to = (goal.wrapping_add(edge) >> 8) as u8;
        if backward && to > from {
            to = 0;
        }
        if !backward && to < from {
            to = if axis == 0 { self.width } else { self.height };
        }
        let cross = pos[1 - axis];
        let i = 2 * (1 - axis);
        let mut row = (cross.wrapping_add(bounds[i] as u16) >> 8) as u8;
        let end = ((cross.wrapping_add(bounds[i + 1] as u16) >> 8) as u8).wrapping_add(1);
        let mask = match (axis, backward) {
            (0, true) => 8,
            (0, false) => 4,
            (_, true) => 2,
            _ => 1,
        };
        while row != end {
            let mut col = from;
            loop {
                let (x, y) = if axis == 0 { (col, row) } else { (row, col) };
                if self.tile(cart, x, y)? & mask != 0 {
                    let base = (u16::from(col) << 8).wrapping_sub(edge);
                    return Ok(if backward {
                        base.wrapping_add(256)
                    } else {
                        base.wrapping_sub(1)
                    });
                }
                if col == to {
                    break;
                }
                col = if from < to { col + 1 } else { col - 1 };
            }
            row = row.wrapping_add(1);
        }
        Ok(goal)
    }
}

impl Vm {
    pub fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }
    fn actor_position(&self, id: usize) -> [u16; 2] {
        [self.actors[id].x, self.actors[id].y]
    }
    fn set_actor_axis(&mut self, id: usize, axis: usize, v: u16) {
        if axis == 0 {
            self.actors[id].x = v;
        } else {
            self.actors[id].y = v;
        }
    }

    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.motion"
    )]
    fn overlapping(&self, id: usize) -> Option<usize> {
        let rect = |n: usize| {
            let a = &self.actors[n];
            [
                a.x.wrapping_add(a.bounds[0] as u16),
                a.x.wrapping_add(a.bounds[1] as u16),
                a.y.wrapping_add(a.bounds[2] as u16),
                a.y.wrapping_add(a.bounds[3] as u16),
            ]
        };
        let [l, r, t, b] = rect(id);
        let mut node = Some(0);
        while let Some(other) = node {
            if other != id && self.actors[other].flags & 8 != 0 {
                let [left, right, top, bottom] = rect(other);
                if left <= r && right >= l && top <= b && bottom >= t {
                    return Some(other);
                }
            }
            node = self.previous_actor(other);
        }
        None
    }

    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.motion"
    )]
    fn move_init(
        &mut self,
        cart: &mut impl Cartridge,
        id: usize,
        attr: u8,
        params: Word,
    ) -> Result<[u16; 2], Error> {
        let pos = self.actor_position(id).map(|v| v & 0xffe0);
        let mut dest = [
            self.read_word(params.offset(1)),
            self.read_word(params.offset(2)),
        ];
        if attr & 0x18 != 0 {
            for i in 0..2 {
                let raw = pos[i].saturating_add_signed(dest[i] as i16);
                dest[i] = raw & if attr & 8 != 0 { 0xffe0 } else { 0xff00 };
            }
        }
        if attr & 2 != 0 {
            let mut origin = pos;
            let first = usize::from(attr & 1 == 0);
            for axis in [first, 1 - first] {
                dest[axis] = self.world.collision.limit(
                    cart,
                    axis,
                    origin,
                    self.actors[id].bounds,
                    dest[axis],
                )?;
                origin[axis] = dest[axis];
            }
        }
        self.actors[id].flags &= !0x80;
        self.actors[id].x = pos[0];
        self.actors[id].y = pos[1];
        self.store_word(params.offset(1), dest[0]);
        self.store_word(params.offset(2), dest[1]);
        Ok(dest)
    }

    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.motion"
    )]
    fn move_legacy(
        &mut self,
        cart: &mut impl Cartridge,
        id: usize,
        attr: u8,
        params: Word,
    ) -> Result<bool, Error> {
        let mut flags = self.thread_flags();
        if flags == 0 {
            let dest = self.move_init(cart, id, attr, params)?;
            let pos = self.actor_position(id);
            self.actors[id].animate(self.actors[id].direction.wrapping_add(4))?;
            flags = if attr & 4 != 0 {
                3
            } else if attr & 1 != 0 {
                1
            } else {
                2
            };
            for axis in 0..2 {
                if pos[axis] == dest[axis] {
                    flags |= 1 << (1 - axis);
                } else {
                    flags |= 64 << axis;
                }
                if pos[axis] > dest[axis] {
                    flags |= 4 << axis;
                }
            }
            self.set_thread_flags(flags);
            return Ok(true);
        }
        if self.actors[id].flags & 128 != 0 {
            return Ok(false);
        }
        for axis in 0..2 {
            let required = 65 << axis;
            if flags & required != required {
                continue;
            }
            let back = flags & (4 << axis) != 0;
            let dir = match (axis, back) {
                (0, true) => 3,
                (0, false) => 1,
                (_, true) => 2,
                _ => 0,
            };
            let goal = self.read_word(params.offset(1 + axis as u16));
            let start = self.actor_position(id)[axis];
            let speed = u16::from(self.actors[id].move_speed);
            let next = if back {
                start.wrapping_sub(speed)
            } else {
                start.wrapping_add(speed)
            };
            self.set_actor_axis(id, axis, next);
            if let Some(hit) = (attr & 32 != 0).then(|| self.overlapping(id)).flatten() {
                let idx = axis * 2 + usize::from(back);
                let edge = self.actor_position(hit)[axis]
                    .wrapping_add(self.actors[hit].bounds[idx] as u16)
                    .wrapping_sub(self.actors[id].bounds[idx ^ 1] as u16);
                self.set_actor_axis(
                    id,
                    axis,
                    if back {
                        edge.wrapping_add(1)
                    } else {
                        edge.wrapping_sub(1)
                    },
                );
                flags = 0;
                break;
            }
            if flags & (16 << axis) == 0 {
                self.actors[id].face(dir, true)?;
                flags |= 16 << axis;
            }
            if (back && next <= goal) || (!back && next >= goal) {
                self.set_actor_axis(id, axis, goal);
                flags = (flags | (1 << (1 - axis))) & !required;
            }
        }
        if flags & 192 == 0 {
            self.set_thread_flags(0);
            self.actors[id].animate(self.actors[id].direction)?;
            return Ok(false);
        }
        self.set_thread_flags(flags);
        Ok(true)
    }

    #[cfg_attr(all(feature = "native-sm83", target_arch = "sm83"), inline(never))]
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.motion"
    )]
    fn move_actor_banked(
        &mut self,
        op: u8,
        stream: &mut Stream<'_, impl Cartridge>,
    ) -> Result<bool, Error> {
        let attr = if op >= 0x8f { stream.byte()? } else { 0 };
        let n = match op {
            0x30 => 4,
            0x88 => 1,
            _ => 3,
        };
        let params = self.span(stream.word()? as i16, n)?;
        let id = self.actor_id(params)?;
        let speed = self.actors[id].move_speed;
        let pos = self.actor_position(id);
        if op == 0x30 {
            return self.move_legacy(
                stream.cart,
                id,
                self.read_word(params.offset(3)) as u8,
                params,
            );
        }
        if op == 0x8f {
            self.move_init(stream.cart, id, attr, params)?;
            return Ok(false);
        }
        if op == 0x88 {
            self.actors[id].flags |= 128;
            let goal = pos.map(|v| (v & 0xff00).wrapping_add(if v & 128 != 0 { 256 } else { 0 }));
            for axis in 0..2 {
                self.set_actor_axis(id, axis, advance(pos[axis], goal[axis], speed));
            }
            return Ok(self.actor_position(id) != goal);
        }
        if self.actors[id].flags & 128 != 0 {
            return Ok(false);
        }
        let mut done = true;
        for (axis, start) in pos.into_iter().enumerate() {
            if (axis == 0 && op == 0x91) || (axis == 1 && op == 0x90) {
                continue;
            }
            let goal = self.read_word(params.offset(1 + axis as u16));
            if start == goal {
                continue;
            }
            let back = goal < start;
            let next = if back {
                start.wrapping_sub(u16::from(speed))
            } else {
                start.wrapping_add(u16::from(speed))
            };
            self.set_actor_axis(id, axis, next);
            if attr & 32 != 0 && self.overlapping(id).is_some() {
                self.set_actor_axis(id, axis, start);
                self.store_word(
                    params.offset(2 - axis as u16),
                    self.actor_position(id)[1 - axis],
                );
                if op != 0x92 {
                    self.actors[id].animate(self.actors[id].direction)?;
                    return Ok(false);
                }
                // The XY handler tests overshoot after rolling back the axis.
            }
            let now = self.actor_position(id)[axis];
            if (back && now <= goal) || (!back && now >= goal) {
                self.set_actor_axis(id, axis, goal);
            } else if now != start || speed == 0 {
                done = false;
            }
        }
        if done {
            self.actors[id].animate(self.actors[id].direction)?;
        }
        Ok(!done)
    }

    pub(super) fn move_actor(
        &mut self,
        op: u8,
        stream: &mut Stream<'_, impl Cartridge>,
    ) -> Result<bool, Error> {
        #[cfg(all(feature = "native-sm83", target_arch = "sm83"))]
        {
            let banks = stream.cart.code_banks().ok_or(Error::UnavailableMapper)?;
            unsafe { banks.run(5, || self.move_actor_banked(op, stream)) }
        }
        #[cfg(not(all(feature = "native-sm83", target_arch = "sm83")))]
        self.move_actor_banked(op, stream)
    }
}
