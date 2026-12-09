use crate::{Fault, Machine, Step};

const Z: u8 = 0x80;
const N: u8 = 0x40;
const H: u8 = 0x20;
const C: u8 = 0x10;

fn zero(value: u8) -> u8 {
    if value == 0 {
        Z
    } else {
        0
    }
}

impl Machine {
    /// Execute one instruction, interrupt entry or idle machine cycle.
    /// Illegal instructions leave a latched fault until reset or replacement.
    pub(crate) fn execute_step(&mut self, pending: u8) -> Result<Step, Fault> {
        if let Some(fault) = self.fault {
            return Err(fault);
        }
        if self.stopped {
            return Ok(Step::Stopped);
        }
        if pending != 0 {
            self.halted = false;
            if self.regs.ime {
                let index = pending.trailing_zeros() as u16;
                let vector = 0x40 + index * 8;
                self.regs.ime = false;
                self.enable_pending = false;
                self.bus.acknowledge(index);
                self.bus.tick();
                self.bus.tick();
                let return_pc = self.regs.pc.wrapping_sub(self.halt_bug as u16);
                self.halt_bug = false;
                self.push(return_pc);
                self.bus.tick();
                self.regs.pc = vector;
                return Ok(Step::Interrupt { vector });
            }
        }
        if self.halted {
            self.bus.halt_tick();
            return Ok(Step::Halted);
        }

        let pc = self.regs.pc;
        let op = self.bus.read(pc);
        if !self.halt_bug {
            self.regs.pc = pc.wrapping_add(1);
        }
        self.halt_bug = false;
        let enable = std::mem::take(&mut self.enable_pending);
        if !self.execute(op) {
            self.regs.pc = pc;
            let fault = Fault {
                pc,
                opcode: op,
                last_frame: self.last_frame(),
            };
            self.fault = Some(fault);
            return Err(fault);
        }
        // EI becomes effective after the following instruction, unless it was DI.
        if enable && op != 0xf3 {
            self.regs.ime = true;
        }
        Ok(Step::Instruction)
    }

    fn byte(&mut self) -> u8 {
        let value = self.bus.read(self.regs.pc);
        self.regs.pc = self.regs.pc.wrapping_add(1);
        value
    }

    fn word(&mut self) -> u16 {
        u16::from_le_bytes([self.byte(), self.byte()])
    }

    fn push(&mut self, value: u16) {
        for byte in value.to_be_bytes() {
            self.regs.sp = self.regs.sp.wrapping_sub(1);
            self.bus.write(self.regs.sp, byte);
        }
    }

    fn pop(&mut self) -> u16 {
        let lo = self.bus.read(self.regs.sp);
        let hi = self.bus.read(self.regs.sp.wrapping_add(1));
        self.regs.sp = self.regs.sp.wrapping_add(2);
        u16::from_le_bytes([lo, hi])
    }

    fn pair(&mut self, id: u8) -> &mut u16 {
        match id {
            0 => &mut self.regs.bc,
            1 => &mut self.regs.de,
            2 => &mut self.regs.hl,
            3 => &mut self.regs.sp,
            _ => unreachable!(),
        }
    }

    // Register code 6 is the memory operand at HL, with an extra bus transfer.
    fn operand(&mut self, id: u8) -> u8 {
        match id {
            6 => self.bus.read(self.regs.hl),
            7 => self.regs.a,
            _ => self.pair(id >> 1).to_be_bytes()[(id & 1) as usize],
        }
    }

    fn store(&mut self, id: u8, value: u8) {
        match id {
            6 => self.bus.write(self.regs.hl, value),
            7 => self.regs.a = value,
            _ => {
                let pair = self.pair(id >> 1);
                let mut bytes = pair.to_be_bytes();
                bytes[(id & 1) as usize] = value;
                *pair = u16::from_be_bytes(bytes);
            }
        }
    }

    fn condition(&self, id: u8) -> bool {
        let flag = if id < 2 { Z } else { C };
        (self.regs.f & flag != 0) == (id & 1 != 0)
    }

    fn alu(&mut self, kind: u8, value: u8) {
        let a = self.regs.a;
        let carry = u8::from(self.regs.f & C != 0 && matches!(kind, 1 | 3));
        let (result, flags) = match kind {
            0 | 1 => {
                let sum = a as u16 + value as u16 + carry as u16;
                let half = (a & 15) + (value & 15) + carry > 15;
                (sum as u8, (H * half as u8) | (C * (sum > 255) as u8))
            }
            2 | 3 | 7 => {
                let half = (a & 15) < (value & 15) + carry;
                let borrow = (a as u16) < value as u16 + carry as u16;
                (
                    a.wrapping_sub(value).wrapping_sub(carry),
                    N | (H * half as u8) | (C * borrow as u8),
                )
            }
            4 => (a & value, H),
            5 => (a ^ value, 0),
            6 => (a | value, 0),
            _ => unreachable!(),
        };
        self.regs.f = flags | zero(result);
        if kind != 7 {
            self.regs.a = result;
        }
    }

    fn decimal_adjust(&mut self) {
        let r = &mut self.regs;
        let add = r.f & N == 0;
        let carry = r.f & C != 0 || (add && r.a > 0x99);
        let half = r.f & H != 0 || (add && r.a & 15 > 9);
        let adjust = 0x60 * carry as u8 + 6 * half as u8;
        r.a = if add {
            r.a.wrapping_add(adjust)
        } else {
            r.a.wrapping_sub(adjust)
        };
        r.f = (r.f & N) | zero(r.a) | (C * carry as u8);
    }

    fn rotate(&mut self, kind: u8, value: u8) -> u8 {
        let carry = (self.regs.f & C) >> 4;
        let (result, out) = match kind {
            0 => (value.rotate_left(1), value >> 7),
            1 => (value.rotate_right(1), value & 1),
            2 => (value << 1 | carry, value >> 7),
            3 => (value >> 1 | carry << 7, value & 1),
            4 => (value << 1, value >> 7),
            5 => ((value as i8 >> 1) as u8, value & 1),
            6 => (value.rotate_left(4), 0),
            7 => (value >> 1, value & 1),
            _ => unreachable!(),
        };
        self.regs.f = zero(result) | (out * C);
        result
    }

    fn prefixed(&mut self) {
        let op = self.byte();
        let id = op & 7;
        let value = self.operand(id);
        let bit = (op >> 3) & 7;
        let result = match op >> 6 {
            0 => self.rotate(bit, value),
            1 => {
                self.regs.f = (self.regs.f & C) | H | zero(value & (1 << bit));
                return;
            }
            2 => value & !(1 << bit),
            _ => value | (1 << bit),
        };
        self.store(id, result);
    }

    fn add_hl(&mut self, value: u16) {
        let hl = self.regs.hl;
        let (result, carry) = hl.overflowing_add(value);
        let half = (hl & 0xfff) + (value & 0xfff) > 0xfff;
        self.regs.f = (self.regs.f & Z) | (H * half as u8) | (C * carry as u8);
        self.regs.hl = result;
        self.bus.tick();
    }

    fn sp_offset(&mut self) -> u16 {
        let offset = self.byte();
        let sp = self.regs.sp;
        let half = (sp & 15) + (offset as u16 & 15) > 15;
        let carry = (sp & 255) + offset as u16 > 255;
        self.regs.f = (H * half as u8) | (C * carry as u8);
        self.bus.tick();
        sp.wrapping_add_signed(offset as i8 as i16)
    }

    fn call(&mut self, address: u16) {
        self.bus.tick();
        self.push(self.regs.pc);
        self.regs.pc = address;
    }

    fn ret(&mut self) {
        self.regs.pc = self.pop();
        self.bus.tick();
    }

    fn execute(&mut self, op: u8) -> bool {
        let dst = (op >> 3) & 7;
        let pair = (op >> 4) & 3;
        match op {
            0x00 => {}
            0x01 | 0x11 | 0x21 | 0x31 => *self.pair(pair) = self.word(),
            0x02 | 0x12 | 0x22 | 0x32 | 0x0a | 0x1a | 0x2a | 0x3a => {
                let addr = *self.pair(pair.min(2));
                if op & 8 == 0 {
                    self.bus.write(addr, self.regs.a);
                } else {
                    self.regs.a = self.bus.read(addr);
                }
                if pair == 2 {
                    self.regs.hl = addr.wrapping_add(1);
                }
                if pair == 3 {
                    self.regs.hl = addr.wrapping_sub(1);
                }
            }
            0x03 | 0x13 | 0x23 | 0x33 | 0x0b | 0x1b | 0x2b | 0x3b => {
                let word = self.pair(pair);
                *word = if op & 8 == 0 {
                    word.wrapping_add(1)
                } else {
                    word.wrapping_sub(1)
                };
                self.bus.tick();
            }
            0x04 | 0x0c | 0x14 | 0x1c | 0x24 | 0x2c | 0x34 | 0x3c | 0x05 | 0x0d | 0x15 | 0x1d
            | 0x25 | 0x2d | 0x35 | 0x3d => {
                let old = self.operand(dst);
                let (value, flags) = if op & 1 == 0 {
                    (old.wrapping_add(1), H * (old & 15 == 15) as u8)
                } else {
                    (old.wrapping_sub(1), N | (H * (old & 15 == 0) as u8))
                };
                self.regs.f = (self.regs.f & C) | flags | zero(value);
                self.store(dst, value);
            }
            0x06 | 0x0e | 0x16 | 0x1e | 0x26 | 0x2e | 0x36 | 0x3e => {
                let value = self.byte();
                self.store(dst, value);
            }
            0x07 | 0x0f | 0x17 | 0x1f => {
                self.regs.a = self.rotate(dst, self.regs.a);
                self.regs.f &= !Z;
            }
            0x08 => {
                let addr = self.word();
                let [lo, hi] = self.regs.sp.to_le_bytes();
                self.bus.write(addr, lo);
                self.bus.write(addr.wrapping_add(1), hi);
            }
            0x09 | 0x19 | 0x29 | 0x39 => {
                let value = *self.pair(pair);
                self.add_hl(value);
            }
            0x10 => {
                // Normal DMG STOP consumes its padding byte without an extra cycle.
                self.regs.pc = self.regs.pc.wrapping_add(1);
                self.bus.reset_divider();
                self.stopped = !self.bus.switch_speed() && self.bus.peek(0xff00) & 15 == 15;
            }
            0x18 | 0x20 | 0x28 | 0x30 | 0x38 => {
                let displacement = self.byte() as i8;
                if op == 0x18 || self.condition(dst & 3) {
                    self.regs.pc = self.regs.pc.wrapping_add_signed(displacement.into());
                    self.bus.tick();
                }
            }
            0x27 => self.decimal_adjust(),
            0x2f => {
                self.regs.a = !self.regs.a;
                self.regs.f |= H | N;
            }
            0x37 => self.regs.f = (self.regs.f & Z) | C,
            0x3f => self.regs.f = (self.regs.f & (Z | C)) ^ C,
            0x76 => {
                self.halt_bug = !self.regs.ime && self.bus.pending() != 0;
                self.halted = !self.halt_bug;
            }
            0x40..=0x7f => {
                let value = self.operand(op & 7);
                self.store(dst, value);
            }
            0x80..=0xbf => {
                let value = self.operand(op & 7);
                self.alu(dst, value);
            }
            0xc0 | 0xc8 | 0xd0 | 0xd8 => {
                self.bus.tick();
                if self.condition(dst) {
                    self.ret();
                }
            }
            0xc1 | 0xd1 | 0xe1 => *self.pair(pair) = self.pop(),
            0xf1 => {
                let [f, a] = self.pop().to_le_bytes();
                self.regs.a = a;
                self.regs.f = f & 0xf0;
            }
            0xc2 | 0xca | 0xd2 | 0xda | 0xc3 => {
                let address = self.word();
                if op == 0xc3 || self.condition(dst) {
                    self.bus.tick();
                    self.regs.pc = address;
                }
            }
            0xc4 | 0xcc | 0xd4 | 0xdc | 0xcd => {
                let address = self.word();
                if op == 0xcd || self.condition(dst) {
                    self.call(address);
                }
            }
            0xc5 | 0xd5 | 0xe5 | 0xf5 => {
                let value = if pair == 3 {
                    u16::from_be_bytes([self.regs.a, self.regs.f])
                } else {
                    *self.pair(pair)
                };
                self.bus.tick();
                self.push(value);
            }
            0xc6 | 0xce | 0xd6 | 0xde | 0xe6 | 0xee | 0xf6 | 0xfe => {
                let value = self.byte();
                self.alu(dst, value);
            }
            0xc7 | 0xcf | 0xd7 | 0xdf | 0xe7 | 0xef | 0xf7 | 0xff => self.call((op & 0x38).into()),
            0xc9 => self.ret(),
            0xcb => self.prefixed(),
            0xd9 => {
                self.ret();
                self.regs.ime = true;
            }
            0xe0 | 0xf0 | 0xe2 | 0xf2 | 0xea | 0xfa => {
                let address = match op & 15 {
                    0 => 0xff00 | self.byte() as u16,
                    2 => 0xff00 | (self.regs.bc & 255),
                    _ => self.word(),
                };
                if op & 0x10 == 0 {
                    self.bus.write(address, self.regs.a);
                } else {
                    self.regs.a = self.bus.read(address);
                }
            }
            0xe8 => {
                self.regs.sp = self.sp_offset();
                self.bus.tick();
            }
            0xe9 => self.regs.pc = self.regs.hl,
            0xf3 => {
                self.regs.ime = false;
                self.enable_pending = false;
            }
            0xf8 => self.regs.hl = self.sp_offset(),
            0xf9 => {
                self.regs.sp = self.regs.hl;
                self.bus.tick();
            }
            0xfb => self.enable_pending = true,
            _ => return false,
        }
        true
    }
}
