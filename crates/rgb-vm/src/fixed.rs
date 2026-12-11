//! Compact scheduler for a fully mapped, side-effect-free script.
//! Keep the cursor and observer in one loop so SM83 builds without tracing
//! do not construct and return a Step for every instruction.
use super::{
    commit_word, joypad, Error, Outcome, Pass, Step, Vm, Word, INSTRUCTIONS_PER_PASS, STACK_WORDS,
};

impl Vm {
    // Only called after a checked write, while depth is unchanged. This lets
    // unobserved builds discard the Word entirely, including its stack offset.
    fn resolved(&self, index: i16) -> Word {
        if index < 0 {
            Word::Stack((i16::from(self.depth) + index) as u8)
        } else {
            Word::Global(index as u16)
        }
    }

    // Negative variables count backwards from the live stack top. The sum
    // cannot overflow i16 when index is negative and depth is at most 64.
    fn slot(&mut self, index: i16) -> Option<&mut u16> {
        if index < 0 {
            let pos = i16::from(self.depth) + index;
            if pos < 0 {
                return None;
            }
            self.stack.get_mut(pos as usize)
        } else {
            self.globals.get_mut(index as usize)
        }
    }

    pub(super) fn fixed_pass(
        &mut self,
        rom: rgb_hal::FixedRom<'_>,
        joy0: u8,
        mut observe: impl FnMut(Step, &Self),
    ) -> Result<Pass, Error> {
        if self.finished {
            return Ok(Pass::Done);
        }
        // A PC below origin wraps beyond the fixed bank. Allow an empty
        // suffix at the end, where the normal opcode check reports the fault.
        let origin = rom.origin();
        let bytes = rom.bytes();
        let offset = usize::from(self.pc.wrapping_sub(origin));
        if offset > bytes.len() {
            return Err(Error::MissingByte {
                bank: self.bank,
                address: self.pc,
            });
        }
        let mut code = &bytes[offset..];
        for _ in 0..INSTRUCTIONS_PER_PASS {
            let pc = self.pc;
            let mut write = None;
            let mut outcome = Outcome::Continue;
            let Some(&opcode) = code.first() else {
                return Err(Error::MissingByte {
                    bank: self.bank,
                    address: pc,
                });
            };
            // Dispatch on the byte already read. The slice patterns check
            // operand lengths without testing that byte again. Keep SET and
            // SET_CONST separate so only SET decodes a source variable.
            match (opcode, code) {
                (0x00, _) => {
                    self.finished = true;
                    outcome = Outcome::Done;
                }
                (0x01, [_, hi, lo, rest @ ..]) => {
                    let index = self.depth;
                    if usize::from(index) == STACK_WORDS {
                        return Err(Error::StackOverflow);
                    }
                    let value = u16::from_be_bytes([*hi, *lo]);
                    commit_word(&mut self.stack[usize::from(index)], value);
                    self.depth += 1;
                    write = Some((Word::Stack(index), value));
                    self.pc += 3;
                    code = rest;
                }
                (0x02, [_, count, rest @ ..]) => {
                    self.depth = self
                        .depth
                        .checked_sub(*count)
                        .ok_or(Error::StackUnderflow)?;
                    self.pc += 2;
                    code = rest;
                }
                (0x09, [_, hi, lo, ..]) => {
                    self.pc = u16::from_be_bytes([*hi, *lo]);
                    // Reuse the pass mapping. An invalid jump still commits
                    // and only faults on the next fetch, even across Busy.
                    let at = usize::from(self.pc.wrapping_sub(origin));
                    code = if at <= bytes.len() { &bytes[at..] } else { &[] };
                }
                (0x18, _) => {
                    self.pc += 1;
                    outcome = Outcome::Idle;
                }
                (0x54, [_, pad, hi, lo, rest @ ..]) => {
                    let index = i16::from_be_bytes([*hi, *lo]);
                    // Resolve the destination before validating the pad. The
                    // unsigned check excludes every stack-relative variable.
                    let slot = if (index as u16) < super::GLOBAL_WORDS as u16 {
                        &mut self.globals[index as usize]
                    } else {
                        self.slot(index).ok_or(Error::InvalidVariable(index))?
                    };
                    let value = if *pad == 0 {
                        u16::from(joy0)
                    } else {
                        joypad(*pad, joy0)?
                    };
                    commit_word(slot, value);
                    write = Some((self.resolved(index), value));
                    self.pc = pc + 4;
                    code = rest;
                }
                (0x14, [_, hi, lo, dst_hi, dst_lo, rest @ ..]) => {
                    let value = u16::from_be_bytes([*hi, *lo]);
                    let index = i16::from_be_bytes([*dst_hi, *dst_lo]);
                    let slot = self.slot(index).ok_or(Error::InvalidVariable(index))?;
                    commit_word(slot, value);
                    write = Some((self.resolved(index), value));
                    self.pc += 5;
                    code = rest;
                }
                (0x13, [_, hi, lo, dst_hi, dst_lo, rest @ ..]) => {
                    let source = i16::from_be_bytes([*hi, *lo]);
                    let value = *self.slot(source).ok_or(Error::InvalidVariable(source))?;
                    let index = i16::from_be_bytes([*dst_hi, *dst_lo]);
                    let slot = self.slot(index).ok_or(Error::InvalidVariable(index))?;
                    commit_word(slot, value);
                    write = Some((self.resolved(index), value));
                    self.pc += 5;
                    code = rest;
                }
                (0x27, [_, len, id, ..]) => {
                    let parameters = pc + 3;
                    self.pc = parameters.wrapping_add(u16::from(*len));
                    if *id != 0 {
                        outcome = Outcome::Exception {
                            code: *id,
                            parameters,
                            len: *len,
                        };
                    } else {
                        code = rom.tail(self.pc);
                    }
                }
                _ => {
                    // An invalid copy source wins over a truncated destination.
                    // No state has changed for this instruction yet.
                    match code {
                        [0x13, hi, lo, ..] => {
                            let index = i16::from_be_bytes([*hi, *lo]);
                            self.slot(index).ok_or(Error::InvalidVariable(index))?;
                        }
                        [0x01 | 0x02 | 0x09 | 0x13 | 0x14 | 0x27 | 0x54, ..] => {}
                        _ => return Err(Error::UnsupportedOpcode(opcode)),
                    }
                    return Err(Error::MissingByte {
                        bank: self.bank,
                        address: pc + code.len() as u16,
                    });
                }
            }
            observe(
                Step {
                    pc,
                    opcode,
                    write,
                    outcome,
                },
                self,
            );
            match outcome {
                Outcome::Continue => {}
                Outcome::Done => return Ok(Pass::Done),
                Outcome::Idle => return Ok(Pass::Idle),
                Outcome::Exception {
                    code,
                    parameters,
                    len,
                } => {
                    return Ok(Pass::Exception {
                        code,
                        parameters,
                        len,
                    })
                }
            }
        }
        Ok(Pass::Busy)
    }
}
