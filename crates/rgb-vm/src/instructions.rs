//! Control flow and variable instructions from GBVM's MIT-licensed vm.c.
//! Fixed operands are big-endian on the wire. Inline switch entries and
//! words in cartridge data use the target's little-endian representation.
use super::{commit_word, Cartridge, Error, Stream, Vm, Word, GLOBAL_WORDS, STACK_WORDS};

// The pinned sine table is symmetric about quarter turns.
const QUARTER_SINE: [i8; 65] = [
    0, 3, 6, 9, 12, 16, 19, 22, 25, 28, 31, 34, 37, 40, 43, 46, 49, 51, 54, 57, 60, 63, 65, 68, 71,
    73, 76, 78, 81, 83, 85, 88, 90, 92, 94, 96, 98, 100, 102, 104, 106, 107, 109, 111, 112, 113,
    115, 116, 117, 118, 120, 121, 122, 122, 123, 124, 125, 125, 126, 126, 126, 127, 127, 127, 127,
];

fn sine(angle: u8) -> i16 {
    let phase = angle & 127;
    let value = i16::from(QUARTER_SINE[usize::from(phase.min(128 - phase))]);
    if angle & 128 == 0 {
        value
    } else {
        -value
    }
}

impl Vm {
    pub(super) fn pop_count(&self, count: u8) -> Result<u8, Error> {
        self.depth.checked_sub(count).ok_or(Error::StackUnderflow)
    }

    pub(super) fn room_for(&self, words: u8) -> Result<u8, Error> {
        let depth = self.depth.checked_add(words).ok_or(Error::StackOverflow)?;
        if usize::from(depth) > STACK_WORDS {
            return Err(Error::StackOverflow);
        }
        Ok(depth)
    }

    fn indirect(&self, word: Word) -> Result<Word, Error> {
        self.variable(self.read_word(word) as i16)
    }

    // A stack-relative operand selects the start once. The C routines then
    // increment a word pointer, including when the span extends past SP.
    pub(super) fn span(&self, index: i16, count: u16) -> Result<Word, Error> {
        let start = self.variable(index)?;
        let (offset, len) = match start {
            Word::Global(i) => (
                usize::from(i),
                GLOBAL_WORDS + super::threads::CONTEXTS * STACK_WORDS,
            ),
            Word::Stack(i) => (usize::from(i), STACK_WORDS),
        };
        if usize::from(count) > len - offset {
            return Err(Error::InvalidVariable(index));
        }
        Ok(start)
    }

    pub(super) fn extended_step(
        &mut self,
        opcode: u8,
        stream: &mut Stream<'_, impl Cartridge>,
    ) -> Result<Option<(Word, u16)>, Error> {
        #[cfg(all(feature = "native-sm83", target_arch = "sm83"))]
        {
            let banks = stream.cart.code_banks().ok_or(Error::UnavailableMapper)?;
            unsafe { banks.run(1, || self.dispatch_extended(opcode, stream)) }
        }
        #[cfg(not(all(feature = "native-sm83", target_arch = "sm83")))]
        self.dispatch_extended(opcode, stream)
    }

    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.dispatch"
    )]
    #[cfg_attr(all(feature = "native-sm83", target_arch = "sm83"), inline(never))]
    fn dispatch_extended(
        &mut self,
        opcode: u8,
        stream: &mut Stream<'_, impl Cartridge>,
    ) -> Result<Option<(Word, u16)>, Error> {
        let mut write = None;
        match opcode {
            0x04 | 0x0a => {
                let destination = stream.word()?;
                let far = opcode == 0x0a;
                let bank = if far { stream.byte()? } else { self.bank };
                let depth = self.room_for(if far { 2 } else { 1 })?;
                let slot = self.depth;
                if far {
                    commit_word(
                        &mut self.active_stack_mut()[usize::from(slot)],
                        stream.address,
                    );
                    write = Some((Word::Stack(slot + 1), u16::from(self.bank)));
                } else {
                    write = Some((Word::Stack(slot), stream.address));
                }
                self.depth = depth;
                self.bank = bank;
                stream.address = destination;
            }
            0x05 | 0x0b => {
                let args = stream.byte()?;
                let far = opcode == 0x0b;
                let ret = self.pop_count(if far { 2 } else { 1 })?;
                self.depth = ret.checked_sub(args).ok_or(Error::StackUnderflow)?;
                stream.address = self.active_stack()[usize::from(ret)];
                if far {
                    self.bank = self.active_stack()[usize::from(ret) + 1] as u8;
                }
            }
            0x06 => {
                let address = stream.word()?;
                let bank = stream.byte()?;
                let size = stream.byte()?;
                let dest = self.variable(stream.word()? as i16)?;
                let mut data = Stream {
                    cart: stream.cart,
                    address,
                    bank,
                };
                let low = data.byte()?;
                let high = if size == 0 { 0 } else { data.byte()? };
                write = Some((dest, u16::from_le_bytes([low, high])));
            }
            0x07 => {
                let pop = stream.byte()?;
                let destination = stream.word()?;
                let counter = self.variable(stream.word()? as i16)?;
                let count = self.read_word(counter);
                if count == 0 {
                    self.depth = self.pop_count(pop)?;
                } else {
                    write = Some((counter, count - 1));
                    stream.address = destination;
                }
            }
            0x08 => {
                let depth = self.pop_count(stream.byte()?)?;
                let cases = stream.byte()?;
                let value = self.read_word(self.variable(stream.word()? as i16)?);
                for _ in 0..cases {
                    let candidate = stream.word()?.swap_bytes();
                    let target = stream.word()?.swap_bytes();
                    if value == candidate {
                        stream.address = target;
                        break;
                    }
                }
                self.depth = depth;
            }
            0x0f | 0x1a => {
                let depth = self.pop_count(stream.byte()?)?;
                let target = stream.word()?;
                let rhs = stream.word()? as i16;
                let lhs = self.read_word(self.variable(stream.word()? as i16)?) as i16;
                let rhs = if opcode == 0x0f {
                    self.read_word(self.variable(rhs)?) as i16
                } else {
                    rhs
                };
                let jump = match stream.byte()? {
                    1 => lhs == rhs,
                    2 => lhs < rhs,
                    3 => lhs <= rhs,
                    4 => lhs > rhs,
                    5 => lhs >= rhs,
                    6 => lhs != rhs,
                    _ => false,
                };
                if jump {
                    stream.address = target;
                }
                self.depth = depth;
            }
            0x10 | 0x11 | 0x2c => {
                let idx = stream.word()? as i16;
                let depth = self.room_for(1)?;
                let value = if opcode == 0x2c {
                    if idx >= 0 {
                        idx as u16
                    } else {
                        self.variable(idx)?;
                        (self.stack_base() as i16 + i16::from(self.depth) + idx) as u16
                    }
                } else {
                    let mut source = self.variable(idx)?;
                    if opcode == 0x10 {
                        source = self.indirect(source)?;
                    }
                    self.read_word(source)
                };
                write = Some((Word::Stack(self.depth), value));
                self.depth = depth;
            }
            0x12 => {
                let delta = stream.byte()? as i8;
                self.depth = if delta >= 0 {
                    self.room_for(delta as u8)?
                } else {
                    self.pop_count(delta.unsigned_abs())?
                };
            }
            0x19 => {
                let idx = stream.word()? as i16;
                let source = if idx < 0 {
                    self.variable(idx)?
                } else if (idx as usize) < STACK_WORDS {
                    Word::Stack(idx as u8)
                } else {
                    return Err(Error::InvalidVariable(idx));
                };
                let dest = self.variable(stream.word()? as i16)?;
                write = Some((dest, self.read_word(source)));
            }
            0x1c => {
                let target = stream.word()?;
                let slot = self.variable(stream.word()? as i16)?;
                let delay = stream.word()?;
                let now = stream
                    .cart
                    .frame_counter()
                    .ok_or(Error::MissingFrameClock)?;
                if now.wrapping_sub(self.read_word(slot)) >= 0x8000 {
                    stream.address = target;
                } else {
                    write = Some((slot, now.wrapping_add(delay)));
                }
            }
            0x23 => {
                let source = self.variable(stream.word()? as i16)?;
                self.rng = self.read_word(source);
            }
            0x24 => {
                let limit = stream.word()?;
                let min = stream.word()?;
                let dest = self.variable(stream.word()? as i16)?;
                if limit == 0 {
                    return Err(Error::ZeroRandomLimit);
                }
                // Constants inferred from the pinned C ROM's seeded output.
                let value = self.random_word() % limit;
                write = Some((dest, min.wrapping_add(value)));
            }
            0x15 => self.rpn(stream)?,
            0x0e => self.begin_thread(stream)?,
            0x25 => {
                self.lock_count = self.lock_count.wrapping_add(1);
                self.threads.locks = self.threads.locks.wrapping_add(1);
            }
            0x26 => {
                if self.lock_count != 0 {
                    self.lock_count -= 1;
                    self.threads.locks = self.threads.locks.wrapping_sub(1);
                }
            }
            0x2b => {
                let dest = self.variable(stream.word()? as i16)?;
                write = Some((dest, u16::from(self.loaded)));
                self.loaded = false;
            }
            0x76 | 0x77 => {
                let count = stream.word()?;
                let operand = stream.word()?;
                let dest = self.span(stream.word()? as i16, count)?;
                let src = if opcode == 0x77 {
                    Some(self.span(operand as i16, count)?)
                } else {
                    None
                };
                for offset in 0..count {
                    let value = match src {
                        Some(start) => self.read_word(start.offset(offset)),
                        None => operand,
                    };
                    self.store_word(dest.offset(offset), value);
                }
            }
            0x28 | 0x29 => {
                let mut src = self.variable(stream.word()? as i16)?;
                let mut dest = self.variable(stream.word()? as i16)?;
                if opcode == 0x28 {
                    dest = self.indirect(dest)?;
                } else {
                    src = self.indirect(src)?;
                }
                write = Some((dest, self.read_word(src)));
            }
            0x89 | 0x8a => {
                let accuracy = stream.byte()?;
                if accuracy > 7 {
                    return Err(Error::InvalidAccuracy(accuracy));
                }
                let angle_ref = self.variable(stream.word()? as i16)?;
                let dest = self.variable(stream.word()? as i16)?;
                let mut angle = self.read_word(angle_ref) as u8;
                if opcode == 0x8a {
                    angle = angle.wrapping_add(64);
                }
                let factor = sine(angle) >> (7 - accuracy);
                let product = (self.read_word(dest) as i16).wrapping_mul(factor);
                write = Some((dest, (product >> accuracy) as u16));
            }
            _ => return self.service(opcode, stream),
        }
        Ok(write)
    }
    fn service(
        &mut self,
        opcode: u8,
        stream: &mut Stream<'_, impl Cartridge>,
    ) -> Result<Option<(Word, u16)>, Error> {
        #[cfg(all(feature = "native-sm83", target_arch = "sm83"))]
        {
            let banks = stream.cart.code_banks().ok_or(Error::UnavailableMapper)?;
            unsafe { banks.run(4, || self.engine_service(opcode, stream)) }
        }
        #[cfg(not(all(feature = "native-sm83", target_arch = "sm83")))]
        self.engine_service(opcode, stream)
    }

    #[cfg_attr(all(feature = "native-sm83", target_arch = "sm83"), inline(never))]
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.engine"
    )]
    fn engine_service(
        &mut self,
        opcode: u8,
        stream: &mut Stream<'_, impl Cartridge>,
    ) -> Result<Option<(Word, u16)>, Error> {
        let mut write = None;
        match opcode {
            0x2e | 0x2f => write = self.save_step(opcode, stream)?,
            0x32 | 0x34 | 0x35 | 0x37 | 0x3a | 0x3c..=0x3f | 0x75 | 0x83 | 0x86 | 0x93..=0x95 => {
                write = self.actor_step(opcode, stream)?;
            }
            0x53 | 0x55 | 0x58 | 0x59 | 0x5f | 0x65 | 0x72 | 0x73 => {
                self.event_step(opcode, stream)?
            }
            0x42 | 0x45 | 0x4e | 0x51 | 0x5d | 0x63 | 0x85 | 0x8b => {
                self.ui_step(opcode, stream)?
            }
            0x78..=0x7b | 0x7f => write = self.mapper_step(opcode, stream)?,
            0x40 | 0x43 => self.load_text(opcode, stream)?,
            _ => return Err(Error::UnsupportedOpcode(opcode)),
        }
        Ok(write)
    }
}

impl Word {
    // Called only with offsets validated by Vm::span.
    pub(super) fn offset(self, offset: u16) -> Self {
        match self {
            Self::Global(i) => Self::Global(i + offset),
            Self::Stack(i) => Self::Stack(i + offset as u8),
        }
    }
}
