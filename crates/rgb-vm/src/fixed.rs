//! Compact scheduler for a fully mapped, side-effect-free script.
//! Keep the cursor and observer in one loop so SM83 builds without tracing
//! do not construct and return a Step for every instruction.
use super::{
    commit_word, joypad, Error, Outcome, Pass, Step, Vm, Word, INSTRUCTIONS_PER_PASS, STACK_WORDS,
};

impl Vm {
    pub(super) fn fixed_pass(
        &mut self,
        rom: rgb_hal::FixedRom<'_>,
        joy0: u8,
        mut observe: impl FnMut(Step, &Self),
    ) -> Result<Pass, Error> {
        if self.finished {
            return Ok(Pass::Done);
        }
        // Only jumps and exception skips need to rebase the cursor.
        let mut code = rom.tail(self.pc);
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
            match code {
                [0x00, ..] => {
                    self.finished = true;
                    outcome = Outcome::Done;
                }
                [0x01, hi, lo, rest @ ..] => {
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
                [0x02, count, rest @ ..] => {
                    self.depth = self
                        .depth
                        .checked_sub(*count)
                        .ok_or(Error::StackUnderflow)?;
                    self.pc += 2;
                    code = rest;
                }
                [0x09, hi, lo, ..] => {
                    self.pc = u16::from_be_bytes([*hi, *lo]);
                    code = rom.tail(self.pc);
                }
                [0x13 | 0x14, hi, lo, dst_hi, dst_lo, rest @ ..] => {
                    let operand = u16::from_be_bytes([*hi, *lo]);
                    let value = if opcode == 0x13 {
                        self.read_word(self.variable(operand as i16)?)
                    } else {
                        operand
                    };
                    let target = self.variable(i16::from_be_bytes([*dst_hi, *dst_lo]))?;
                    self.store(target, value);
                    write = Some((target, value));
                    self.pc += 5;
                    code = rest;
                }
                [0x18, ..] => {
                    self.pc += 1;
                    outcome = Outcome::Idle;
                }
                [0x27, len, id, ..] => {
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
                [0x54, pad, hi, lo, rest @ ..] => {
                    let target = self.variable(i16::from_be_bytes([*hi, *lo]))?;
                    let value = joypad(*pad, joy0)?;
                    self.store(target, value);
                    write = Some((target, value));
                    self.pc += 4;
                    code = rest;
                }
                _ => {
                    // An invalid copy source wins over a truncated destination.
                    // No state has changed for this instruction yet.
                    match code {
                        [0x13, hi, lo, ..] => {
                            self.variable(i16::from_be_bytes([*hi, *lo]))?;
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
