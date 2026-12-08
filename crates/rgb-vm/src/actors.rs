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

    fn animate(&mut self, animation: u8) -> Result<(), Error> {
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

    fn face(&mut self, direction: u8, moving: bool) -> Result<(), Error> {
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

    fn actor_id(&self, params: Word) -> Result<usize, Error> {
        let id = self.read_word(params) as u8;
        if usize::from(id) < MAX_ACTORS {
            Ok(usize::from(id))
        } else {
            Err(Error::InvalidActor(id))
        }
    }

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
                        match slot {
                            Word::Global(i) => {
                                super::commit_word(&mut self.globals[usize::from(i)], x)
                            }
                            Word::Stack(i) => {
                                super::commit_word(&mut self.stack[usize::from(i)], x)
                            }
                        }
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
