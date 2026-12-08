//! GBVM postfix expressions. Relative references remain anchored at entry SP.
use super::{Cartridge, Error, RomAddress, Stream, Vm, Word, STACK_WORDS};

fn sqrt(mut value: u16) -> u16 {
    let mut result = 0;
    let mut bit = 0x4000;
    while bit != 0 {
        let trial = result | bit;
        result >>= 1;
        if value >= trial {
            value -= trial;
            result |= bit;
        }
        bit >>= 2;
    }
    result
}

fn angle(y: i16, x: i16) -> u16 {
    let x = x.clamp(-19, 19);
    let y = y.clamp(-17, 17);
    let a = ATAN[usize::from(x.unsigned_abs())][usize::from(y.unsigned_abs())];
    u16::from(match (x >= 0, y <= 0) {
        (true, true) => 64 - a,
        (true, false) => 64 + a,
        (false, _) if y >= 0 => 192 - a,
        (false, _) => 192u8.wrapping_add(a),
    })
}

fn binary(op: u8, a: i16, b: i16) -> u16 {
    match op {
        1 => u16::from(a == b),
        2 => u16::from(a < b),
        3 => u16::from(a <= b),
        4 => u16::from(a > b),
        5 => u16::from(a >= b),
        6 => u16::from(a != b),
        7 => u16::from(a != 0 && b != 0),
        8 => u16::from(a != 0 || b != 0),
        10 => a.wrapping_add(b) as u16,
        11 => a.wrapping_sub(b) as u16,
        12 => a.wrapping_mul(b) as u16,
        13 | 14 if b == 0 => 0,
        13 => a.wrapping_div(b) as u16,
        14 => a.wrapping_rem(b) as u16,
        15 => (a & b) as u16,
        16 => (a | b) as u16,
        17 => (a ^ b) as u16,
        18 => (a as u16) << (b & 15),
        19 => (a as u16) >> (b & 15),
        20 => a.min(b) as u16,
        21 => a.max(b) as u16,
        _ => angle(a, b),
    }
}

impl Vm {
    fn rpn_ref(&self, idx: i16, entry: u8) -> Result<Word, Error> {
        if idx >= 0 {
            return self.variable(idx);
        }
        let slot = u8::try_from(i16::from(entry) + idx).map_err(|_| Error::InvalidVariable(idx))?;
        Ok(Word::Stack(slot))
    }

    pub(super) fn random_word(&mut self) -> u16 {
        self.rng = self.rng.wrapping_mul(17).wrapping_add(0x5c93);
        self.rng.swap_bytes()
    }

    pub(super) fn rpn(&mut self, stream: &mut Stream<'_, impl Cartridge>) -> Result<(), Error> {
        #[cfg(all(feature = "native-sm83", target_arch = "sm83"))]
        {
            let banks = stream.cart.code_banks().ok_or(Error::UnavailableMapper)?;
            // eval is linked into the math bank. Its helpers and the mapper
            // trampoline can be reached from every switchable bank.
            unsafe { banks.run(4, || self.eval(stream)) }
        }
        #[cfg(not(all(feature = "native-sm83", target_arch = "sm83")))]
        self.eval(stream)
    }

    #[cfg_attr(all(feature = "native-sm83", target_arch = "sm83"), inline(never))]
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.math"
    )]
    fn eval(&mut self, stream: &mut Stream<'_, impl Cartridge>) -> Result<(), Error> {
        let entry = self.depth;
        loop {
            let op = stream.byte()?;
            let value = match op {
                0xff => stream.byte()? as i8 as i16 as u16,
                0xfe => stream.word()?.swap_bytes(),
                0xfa..=0xfd => {
                    let mut slot = self.rpn_ref(stream.word()?.swap_bytes() as i16, entry)?;
                    if op == 0xfa || op == 0xfc {
                        slot = self.rpn_ref(self.read_word(slot) as i16, entry)?;
                    }
                    if op <= 0xfb {
                        let depth = self.pop_count(1)?;
                        let value = self.active_stack()[usize::from(depth)];
                        self.store_word(slot, value);
                        self.depth = depth;
                        continue;
                    }
                    self.read_word(slot)
                }
                0xf7..=0xf9 => {
                    let kind = stream.byte()?;
                    let mut addr = stream.word()?.swap_bytes();
                    if op == 0xf7 {
                        addr = self.read_word(self.rpn_ref(addr as i16, entry)?);
                    }
                    if op == 0xf8 {
                        if matches!(kind, b'i' | b'u' | b'I') {
                            let depth = self.pop_count(1)?;
                            let value = self.active_stack()[usize::from(depth)].to_le_bytes();
                            let count = if kind == b'I' { 2 } else { 1 };
                            for (i, &byte) in value[..count].iter().enumerate() {
                                let dest = addr.wrapping_add(i as u16);
                                if !stream.cart.write_memory(dest, byte) {
                                    return Err(Error::UnmappedAddress(dest));
                                }
                            }
                            self.depth = depth;
                        }
                        continue;
                    }
                    let mut read = |offset: u16| {
                        let a = addr.wrapping_add(offset);
                        match RomAddress::new(stream.bank, a) {
                            Some(rom) => stream.cart.read_rom(rom),
                            None => stream.cart.read_memory(a),
                        }
                        .ok_or(Error::UnmappedAddress(a))
                    };
                    match kind {
                        b'i' => read(0)? as i8 as i16 as u16,
                        b'u' => u16::from(read(0)?),
                        b'I' => u16::from_le_bytes([read(0)?, read(1)?]),
                        _ => {
                            self.depth = self.room_for(1)?;
                            continue;
                        }
                    }
                }
                9 | 23..=27 => {
                    let top = usize::from(self.pop_count(1)?);
                    let a = self.active_stack()[top];
                    self.active_stack_mut()[top] = match op {
                        9 => u16::from(a == 0),
                        23 => (a as i16).unsigned_abs(),
                        24 => !a,
                        25 => a.wrapping_neg(),
                        26 => sqrt(a),
                        _ => self.random_word().checked_rem(a).unwrap_or(0),
                    };
                    continue;
                }
                1..=8 | 10..=22 => {
                    let top = usize::from(self.pop_count(2)?);
                    let stack = self.active_stack_mut();
                    stack[top] = binary(op, stack[top] as i16, stack[top + 1] as i16);
                    self.depth -= 1;
                    continue;
                }
                _ => return Ok(()),
            };
            if usize::from(self.depth) == STACK_WORDS {
                return Err(Error::StackOverflow);
            }
            let pos = usize::from(self.depth);
            self.active_stack_mut()[pos] = value;
            self.depth += 1;
        }
    }
}

// Pinned GBVM src/core/math_atan2.c, atan2_table (MIT).
const ATAN: [[u8; 18]; 20] = [
    [
        64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64,
    ],
    [
        0, 32, 45, 51, 54, 56, 57, 58, 59, 59, 60, 60, 61, 61, 61, 61, 61, 62,
    ],
    [
        0, 19, 32, 40, 45, 48, 51, 53, 54, 55, 56, 57, 57, 58, 58, 59, 59, 59,
    ],
    [
        0, 13, 24, 32, 38, 42, 45, 48, 49, 51, 52, 53, 54, 55, 55, 56, 56, 57,
    ],
    [
        0, 10, 19, 26, 32, 37, 40, 43, 45, 47, 48, 50, 51, 52, 53, 53, 54, 55,
    ],
    [
        0, 8, 16, 22, 27, 32, 36, 39, 41, 43, 45, 47, 48, 49, 50, 51, 52, 52,
    ],
    [
        0, 7, 13, 19, 24, 28, 32, 35, 38, 40, 42, 44, 45, 46, 48, 48, 49, 50,
    ],
    [
        0, 6, 11, 16, 21, 25, 29, 32, 35, 37, 39, 41, 42, 44, 45, 46, 47, 48,
    ],
    [
        0, 5, 10, 15, 19, 23, 26, 29, 32, 34, 37, 38, 40, 42, 43, 44, 45, 46,
    ],
    [
        0, 5, 9, 13, 17, 21, 24, 27, 30, 32, 34, 36, 38, 39, 41, 42, 43, 44,
    ],
    [
        0, 4, 8, 12, 16, 19, 22, 25, 27, 30, 32, 34, 36, 37, 39, 40, 41, 42,
    ],
    [
        0, 4, 7, 11, 14, 17, 20, 23, 26, 28, 30, 32, 34, 35, 37, 38, 39, 41,
    ],
    [
        0, 3, 7, 10, 13, 16, 19, 22, 24, 26, 28, 30, 32, 34, 35, 37, 38, 39,
    ],
    [
        0, 3, 6, 9, 12, 15, 18, 20, 22, 25, 27, 29, 30, 32, 34, 35, 36, 37,
    ],
    [
        0, 3, 6, 9, 11, 14, 16, 19, 21, 23, 25, 27, 29, 30, 32, 33, 35, 36,
    ],
    [
        0, 3, 5, 8, 11, 13, 16, 18, 20, 22, 24, 26, 27, 29, 31, 32, 33, 35,
    ],
    [
        0, 3, 5, 8, 10, 12, 15, 17, 19, 21, 23, 25, 26, 28, 29, 31, 32, 33,
    ],
    [
        0, 2, 5, 7, 9, 12, 14, 16, 18, 20, 22, 23, 25, 27, 28, 29, 31, 32,
    ],
    [
        0, 2, 5, 7, 9, 11, 13, 15, 17, 19, 21, 22, 24, 25, 27, 28, 30, 31,
    ],
    [
        0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 21, 23, 24, 26, 27, 29, 30,
    ],
];
