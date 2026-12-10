//! GBVM actor state. Positions and bounds use the engine's subpixel units.
use super::{Cartridge, Error, Stream, Vm, Word};

pub const MAX_ACTORS: usize = 21;

// The prefix through animations has the packed SM83 actor_t layout. The
// emulator can inspect the same fields at the end of each instruction.
#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct Actor {
    pub flags: u8,
    pub x: u16,
    pub y: u16,
    pub direction: u8,
    pub bounds: [i16; 4],
    pub base_tile: u8,
    pub frame: u8,
    pub frame_start: u8,
    pub frame_end: u8,
    pub animation_tick: u8,
    pub move_speed: u8,
    pub animation: u8,
    pub reserve_tiles: u8,
    pub animations: [[u8; 2]; 8],
    pub sprite: [u8; 3],
    pub script: [u8; 3],
    pub update: [u8; 3],
    pub update_handle: u16,
    pub hit_handle: u16,
    pub collision_group: u8,
    pub(super) next: u16,
    prev: u16,
}

impl Actor {
    pub const EMPTY: Self = Self {
        flags: 0,
        x: 0,
        y: 0,
        direction: 0,
        bounds: [0; 4],
        base_tile: 0,
        frame: 0,
        frame_start: 0,
        frame_end: 0,
        animation_tick: 0,
        move_speed: 0,
        animation: 0,
        reserve_tiles: 0,
        animations: [[0; 2]; 8],
        sprite: [0; 3],
        script: [0; 3],
        update: [0; 3],
        update_handle: 0,
        hit_handle: 0,
        collision_group: 0,
        next: 0,
        prev: 0,
    };

    /// Little-endian actor state for save and trace consumers.
    pub fn state_bytes(&self) -> [u8; 38] {
        let mut out = [0; 38];
        out[0] = self.flags;
        out[1..3].copy_from_slice(&self.x.to_le_bytes());
        out[3..5].copy_from_slice(&self.y.to_le_bytes());
        out[5] = self.direction;
        for (i, value) in self.bounds.into_iter().enumerate() {
            out[6 + 2 * i..8 + 2 * i].copy_from_slice(&value.to_le_bytes());
        }
        out[14..22].copy_from_slice(&[
            self.base_tile,
            self.frame,
            self.frame_start,
            self.frame_end,
            self.animation_tick,
            self.move_speed,
            self.animation,
            self.reserve_tiles,
        ]);
        for (i, range) in self.animations.iter().enumerate() {
            out[22 + 2 * i..24 + 2 * i].copy_from_slice(range);
        }
        out
    }

    pub(super) fn animate(&mut self, animation: u8) -> Result<(), Error> {
        let &[start, last] = self
            .animations
            .get(usize::from(animation))
            .ok_or(Error::InvalidAnimation(animation))?;
        self.animation = animation;
        let end = last.wrapping_add(1);
        if (start, end) != (self.frame_start, self.frame_end) {
            self.frame = start;
            self.frame_start = start;
            self.frame_end = end;
        }
        Ok(())
    }

    pub(super) fn face(&mut self, direction: u8, moving: bool) -> Result<(), Error> {
        self.animate(direction.wrapping_add(if moving { 4 } else { 0 }))?;
        self.direction = direction;
        Ok(())
    }
}

impl Vm {
    pub fn actors(&self) -> &[Actor; MAX_ACTORS] {
        &self.actors
    }
    pub fn actors_mut(&mut self) -> &mut [Actor; MAX_ACTORS] {
        &mut self.actors
    }

    fn actor_base(&self) -> u16 {
        #[cfg(target_arch = "sm83")]
        {
            self.actors.as_ptr() as u16
        }
        #[cfg(not(target_arch = "sm83"))]
        {
            0xc000
        }
    }

    fn actor_ptr(&self, id: usize) -> u16 {
        self.actor_base() + (id * core::mem::size_of::<Actor>()) as u16
    }
    pub(super) fn actor_at(&self, addr: u16) -> Option<usize> {
        let offset = usize::from(addr.checked_sub(self.actor_base())?);
        let stride = core::mem::size_of::<Actor>();
        (offset % stride == 0 && offset / stride < MAX_ACTORS).then_some(offset / stride)
    }
    pub(super) fn previous_actor(&self, id: usize) -> Option<usize> {
        self.actor_at(self.actors[id].prev)
    }

    fn move_list(&mut self, id: usize, dest: usize) {
        let (p, n) = (self.actors[id].prev, self.actors[id].next);
        if let Some(i) = self.actor_at(p) {
            self.actors[i].next = n;
        } else {
            self.world.heads[dest ^ 1] = n;
        }
        if let Some(i) = self.actor_at(n) {
            self.actors[i].prev = p;
        }
        let head = self.world.heads[dest];
        let ptr = self.actor_ptr(id);
        if let Some(i) = self.actor_at(head) {
            self.actors[i].prev = ptr;
        }
        self.actors[id].next = head;
        self.actors[id].prev = 0;
        self.world.heads[dest] = ptr;
    }

    pub fn actor_list_heads(&self) -> &[u16; 2] {
        &self.world.heads
    }

    pub fn actor_links(&self, id: usize) -> [u8; 4] {
        let link = |v| self.actor_at(v).map_or(0, |i| i as u8 + 1);
        [
            link(self.actors[id].prev),
            link(self.actors[id].next),
            link(self.world.heads[0]),
            link(self.world.heads[1]),
        ]
    }

    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.engine"
    )]
    pub(super) fn actor_lifecycle(&mut self, id: usize, op: u8) -> Result<(), Error> {
        let start = |vm: &mut Self| {
            let [bank, lo, hi] = vm.actors[id].update;
            if bank != 0 {
                vm.spawn_context(
                    u16::from_le_bytes([lo, hi]),
                    bank,
                    super::threads::Handle::Actor(id as u8),
                    &[],
                );
            }
        };
        let stop = |vm: &mut Self| {
            let h = vm.actors[id].update_handle;
            if h & 0x8000 == 0 {
                vm.terminate_thread(h as u8);
            }
        };
        match op {
            0x74 => stop(self),
            0x8e => {
                if self.actors[id].update_handle & 0x8000 != 0 {
                    start(self);
                }
            }
            0x31 if id == 0 => self.actors[0].flags &= !2,
            0x33 if id == 0 => self.actors[0].flags |= 2,
            0x31 => {
                let a = &mut self.actors[id];
                a.flags &= !64;
                if a.flags & 32 != 0 {
                    return Ok(());
                }
                if a.flags & 1 == 0 {
                    let onscreen = |p: u16, scroll: i16, span: u8| {
                        let tile = ((p >> 9) as u8).wrapping_add(67);
                        let from = ((scroll >> 4) as u8).wrapping_add(64);
                        tile >= from && tile <= from.wrapping_add(6 + span)
                    };
                    if !onscreen(a.x, self.world.scroll[0], 10)
                        || !onscreen(a.y, self.world.scroll[1], 9)
                    {
                        if a.flags & 16 == 0 {
                            return Ok(());
                        }
                        a.flags |= 64;
                    }
                }
                a.flags |= 32;
                a.animate(a.direction)?;
                a.update_handle = 0x8000;
                a.hit_handle = 0x8000;
                self.move_list(id, 0);
                start(self);
            }
            _ => {
                let a = &mut self.actors[id];
                a.flags |= 64;
                if a.flags & 32 != 0 {
                    a.flags &= !32;
                    let hit = a.hit_handle;
                    self.move_list(id, 1);
                    stop(self);
                    if hit & 0x8000 == 0 {
                        self.detach_thread(hit as u8);
                    }
                }
            }
        }
        Ok(())
    }

    pub(super) fn actor_id(&self, params: Word) -> Result<usize, Error> {
        let id = self.read_word(params) as u8;
        if usize::from(id) < MAX_ACTORS {
            Ok(usize::from(id))
        } else {
            Err(Error::InvalidActor(id))
        }
    }

    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.engine"
    )]
    pub(super) fn actor_step(
        &mut self,
        opcode: u8,
        stream: &mut Stream<'_, impl Cartridge>,
    ) -> Result<Option<(Word, u16)>, Error> {
        let mut write = None;
        match opcode {
            0x32 | 0x3d | 0x3e | 0x3f => {
                let value = stream.byte()?;
                let flags = if opcode == 0x3f { stream.byte()? } else { 0 };
                let id = self.actor_id(self.variable(stream.word()? as i16)?)?;
                let actor = &mut self.actors[id];
                match opcode {
                    0x32 => actor.face(value, false)?,
                    0x3d => actor.animation_tick = value,
                    0x3e => actor.move_speed = value,
                    _ => actor.flags = (actor.flags & !value) | (flags & value),
                }
            }
            0x31 | 0x33 | 0x74 | 0x8e => {
                let id = self.actor_id(self.variable(stream.word()? as i16)?)?;
                self.actor_lifecycle(id, opcode)?;
            }
            0x34 => {
                let animation = self.read_word(self.variable(stream.word()? as i16)?) as u8;
                let id = self.actor_id(self.variable(stream.word()? as i16)?)?;
                self.actors[id].animate(animation)?;
            }
            0x3c | 0x86 => {
                let dest = self.variable(stream.word()? as i16)?;
                let id = self.actor_id(self.variable(stream.word()? as i16)?)?;
                let direction = self.actors[id].direction;
                let value = if opcode == 0x3c {
                    direction
                } else {
                    *[128, 64, 0, 192]
                        .get(usize::from(direction))
                        .ok_or(Error::InvalidAnimation(direction))?
                };
                write = Some((dest, value.into()));
            }
            _ => {
                let len = match opcode {
                    0x37 => 5,
                    0x35 | 0x3a | 0x94 => 3,
                    0x75 | 0x83 | 0x93 => 2,
                    _ => 1,
                };
                let params = self.span(stream.word()? as i16, len)?;
                let id = self.actor_id(params)?;
                match opcode {
                    0x35 => {
                        self.actors[id].x = self.read_word(params.offset(1));
                        self.actors[id].y = self.read_word(params.offset(2));
                    }
                    0x3a => {
                        let slot = params.offset(1);
                        let x = self.actors[id].x;
                        self.store_word(slot, x);
                        write = Some((params.offset(2), self.actors[id].y));
                    }
                    0x37 => {
                        for i in 0..4 {
                            self.actors[id].bounds[i] =
                                self.read_word(params.offset(1 + i as u16)) as i16;
                        }
                    }
                    0x75 => {
                        let offset = self.read_word(params.offset(1)) as u8;
                        let actor = &mut self.actors[id];
                        let len = i16::from(actor.frame_end) - i16::from(actor.frame_start);
                        if len == 0 {
                            return Err(Error::EmptyAnimation);
                        }
                        actor.frame = actor
                            .frame_start
                            .wrapping_add((i16::from(offset) % len) as u8);
                    }
                    0x83 => {
                        let actor = &self.actors[id];
                        write = Some((
                            params.offset(1),
                            u16::from(actor.frame.wrapping_sub(actor.frame_start)),
                        ));
                    }
                    0x93 | 0x94 => {
                        let horizontal = opcode == 0x93;
                        let target = self.read_word(params.offset(if horizontal { 1 } else { 2 }));
                        let actor = &mut self.actors[id];
                        let pos = if horizontal { actor.x } else { actor.y };
                        if actor.flags & 0x80 == 0 && target != pos {
                            let dir = match (horizontal, target < pos) {
                                (true, true) => 3,
                                (true, false) => 1,
                                (false, true) => 2,
                                (false, false) => 0,
                            };
                            actor.face(dir, true)?;
                        }
                    }
                    0x95 => self.actors[id].animate(self.actors[id].direction.wrapping_add(4))?,
                    _ => return Err(Error::UnsupportedOpcode(opcode)),
                }
            }
        }
        Ok(write)
    }
}
