// SPDX-License-Identifier: MIT
//! Codex IS29GL032 only. See THIRD_PARTY_NOTICES.md and P20 for provenance.
use anyhow::{bail, ensure, Result};
use std::time::{Duration, Instant};
pub const BANK: usize = 16384;
pub const SECTOR: usize = 4 * BANK;
pub const CAPACITY: usize = 256 * BANK;
pub const SAVE: usize = 32768;
const BATCH: usize = 120;
const ECHO: u8 = 1;
const READ: u8 = 2;
const WRITE: u8 = 3;
const PROGRAM: u8 = 4;
const CHIP: [u8; 32] = [
    0x9d, 0x9d, 0x7e, 0x7e, 0, 0, 0x1a, 0x1a, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 0, 0, 255, 255, 255, 255, 255, 255, 0x1d, 0x1d, 1, 1,
];

pub fn validate(data: &[u8]) -> Result<()> {
    ensure!(
        (0x150..=CAPACITY).contains(&data.len())
            && data[0x148] <= 7
            && data.len() == 32768 << data[0x148],
        "ROM length disagrees with header"
    );
    let mapper = data[0x147];
    let ram = data[0x149];
    ensure!(
        match mapper {
            0 => data.len() == 32768 && ram == 0,
            0x19 | 0x1c => ram == 0,
            0x1a | 0x1b | 0x1d | 0x1e => matches!(ram, 2 | 3),
            _ => false,
        },
        "unsupported mapper or RAM size"
    );
    ensure!(
        rgb_rom::header_sum(data) == data[0x14d],
        "invalid header checksum"
    );
    ensure!(
        rgb_rom::global_sum(data) == data[0x14e..0x150],
        "invalid global checksum"
    );
    Ok(())
}
pub trait Device {
    fn identify(&mut self) -> Result<[u8; 80]>;
    fn rom(&mut self, offset: usize, size: usize) -> Result<Vec<u8>>;
    fn save(&mut self, replacement: Option<&[u8]>) -> Result<Vec<u8>>;
    fn flash(&mut self, image: &[u8]) -> Result<()>;
}
pub struct Cart<F>(pub F);
impl<F: FnMut(&[u8]) -> Result<Vec<u8>>> Cart<F> {
    fn batch(&mut self, op: u8, pairs: &[(usize, u8)]) -> Result<Vec<u8>> {
        ensure!(pairs.len() <= BATCH, "oversize packet");
        let mut request = Vec::with_capacity(pairs.len() * 4);
        for &(a, v) in pairs {
            let [lo, hi] = u16::try_from(a)?.to_le_bytes();
            request.extend([op, lo, hi, v]);
        }
        let reply = (self.0)(&request)?;
        ensure!(request.len() == reply.len(), "incomplete Cart Clinic reply");
        let mut data = Vec::with_capacity(pairs.len());
        for (&(addr, v), p) in pairs.iter().zip(reply.as_chunks::<4>().0) {
            let echoed = u16::from_le_bytes([p[1], p[2]]) as usize;
            let offset = match (op, addr) {
                (READ | PROGRAM, 0x4000..=0x7fff) => addr - BANK,
                (READ | WRITE, 0xa000..=0xbfff) => addr - 0xa000,
                _ => addr,
            };
            ensure!(
                p[0] == op && (echoed == addr || echoed == offset) && (op == READ || p[3] == v),
                "Cart Clinic reply mismatch at {addr:#06x}, command {op}"
            );
            data.push(p[3])
        }
        Ok(data)
    }
    fn write(&mut self, a: usize, v: u8) -> Result<()> {
        self.batch(WRITE, &[(a, v)])?;
        Ok(())
    }
    fn command(&mut self, a: usize, v: u8) -> Result<()> {
        self.batch(WRITE, &[(0xaaa, 0xaa), (0x555, 0x55), (a, v)])?;
        Ok(())
    }
    fn read(&mut self, base: usize, n: usize) -> Result<Vec<u8>> {
        let mut out = Vec::with_capacity(n);
        for i in (0..n).step_by(BATCH) {
            let pairs = (i..n.min(i + BATCH))
                .map(|j| (base + j, 0))
                .collect::<Vec<_>>();
            out.extend(self.batch(READ, &pairs)?)
        }
        Ok(out)
    }
    fn transfer(&mut self, op: u8, base: usize, data: &[u8]) -> Result<()> {
        for (i, chunk) in data.chunks(BATCH).enumerate() {
            let pairs = chunk
                .iter()
                .enumerate()
                .filter(|(_, b)| op != PROGRAM || **b != 255)
                .map(|(j, b)| (base + i * BATCH + j, *b))
                .collect::<Vec<_>>();
            if !pairs.is_empty() {
                self.batch(op, &pairs)?;
            }
        }
        Ok(())
    }
    fn select(&mut self, bank: usize) -> Result<usize> {
        if bank == 0 {
            return Ok(0);
        }
        let b = u8::try_from(bank)?;
        self.write(0x3000, 0)?;
        self.write(0x2100, b)?;
        Ok(BANK)
    }
    fn erase(&mut self, index: usize) -> Result<()> {
        let base = self.select(index * 4)?;
        let result = (|| -> Result<()> {
            self.command(0xaaa, 0x80)?;
            self.command(base, 0x30)?;
            let deadline = Instant::now() + Duration::from_secs(10);
            while Instant::now() < deadline {
                if self.batch(READ, &[(base, 0), (base, 0)])? == [255, 255] {
                    for b in index * 4..index * 4 + 4 {
                        let a = self.select(b)?;
                        ensure!(
                            self.read(a, BANK)?.iter().all(|&v| v == 255),
                            "incomplete erase at bank {b}"
                        )
                    }
                    return Ok(());
                }
                std::thread::sleep(Duration::from_millis(20))
            }
            bail!("sector {index} erase timed out")
        })();
        if let Err(e) = result {
            if let Err(reset) = self.command(0, 0xf0) {
                bail!("{e:#}. Flash reset failed: {reset:#}")
            }
            bail!("{e:#}. Reset acknowledged, state unverified")
        }
        Ok(())
    }
}
impl<F: FnMut(&[u8]) -> Result<Vec<u8>>> Device for Cart<F> {
    fn identify(&mut self) -> Result<[u8; 80]> {
        self.batch(ECHO, &[(0x4752, 0x42)])?;
        let chip = self
            .command(0xaaa, 0x90)
            .and_then(|_| self.read(0, CHIP.len()));
        self.command(0, 0xf0)?;
        ensure!(
            chip? == CHIP,
            "unexpected flash ID, expected Codex IS29GL032"
        );
        let h = self.read(0x100, 80)?;
        ensure!(h == self.read(0x100, 80)?, "unstable cartridge header");
        Ok(h.try_into().unwrap())
    }
    fn rom(&mut self, offset: usize, size: usize) -> Result<Vec<u8>> {
        ensure!(
            offset.is_multiple_of(BANK)
                && size.is_multiple_of(BANK)
                && offset < CAPACITY
                && (BANK..=CAPACITY - offset).contains(&size),
            "invalid ROM range"
        );
        let mut out = Vec::with_capacity(size);
        for b in offset / BANK..(offset + size) / BANK {
            let a = self.select(b)?;
            out.extend(self.read(a, BANK)?)
        }
        Ok(out)
    }
    fn save(&mut self, replacement: Option<&[u8]>) -> Result<Vec<u8>> {
        ensure!(
            replacement.is_none_or(|s| s.len() == SAVE),
            "expected full 32 KiB save"
        );
        let result = (|| {
            self.write(0, 10)?;
            let mut out = Vec::with_capacity(SAVE);
            for b in 0..4 {
                self.write(0x4000, b as u8)?;
                let part = replacement.map(|s| &s[b * 8192..(b + 1) * 8192]);
                if let Some(s) = part {
                    self.transfer(WRITE, 0xa000, s)?;
                }
                let data = self.read(0xa000, 8192)?;
                ensure!(
                    part.is_none_or(|p| data == p),
                    "save bank {b} failed readback"
                );
                out.extend(data)
            }
            Ok(out)
        })();
        self.write(0, 0)?;
        result
    }
    fn flash(&mut self, image: &[u8]) -> Result<()> {
        validate(image)?;
        let mut padded = image.to_vec();
        padded.resize(image.len().next_multiple_of(SECTOR), 255);
        // Program the entry sector last.
        for index in (0..padded.len() / SECTOR).rev() {
            self.erase(index)?;
            for b in index * 4..index * 4 + 4 {
                let a = self.select(b)?;
                let part = &padded[b * BANK..(b + 1) * BANK];
                self.transfer(PROGRAM, a, part)?;
                ensure!(self.read(a, BANK)? == part, "bank {b} failed readback")
            }
        }
        Ok(())
    }
}
#[cfg(test)]
pub fn fixture(code: u8, mapper: u8, ram: u8) -> Vec<u8> {
    let mut v = vec![0; 32768 << code];
    v[0x147..0x14a].copy_from_slice(&[mapper, code, ram]);
    v[0x14d] = rgb_rom::header_sum(&v);
    let sum = rgb_rom::global_sum(&v);
    v[0x14e..0x150].copy_from_slice(&sum);
    v
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matrix_and_checksums() {
        for mapper in [0, 1, 0x19, 0x1a, 0x1b, 0x1c, 0x1d, 0x1e, 0x1f] {
            for ram in 0..5 {
                let valid = matches!(
                    (mapper, ram),
                    (0 | 0x19 | 0x1c, 0) | (0x1a | 0x1b | 0x1d | 0x1e, 2 | 3)
                );
                assert_eq!(validate(&fixture(0, mapper, ram)).is_ok(), valid)
            }
        }
        let mut v = fixture(7, 0x19, 0);
        validate(&v).unwrap();
        v[0] += 1;
        assert!(validate(&v).is_err());
        v[0x14d] ^= 1;
        assert!(validate(&v).is_err());
        assert!(validate(&fixture(1, 0, 0)).is_err())
    }
    #[test]
    fn strict_reply() {
        for (op, a, offset, ok) in [
            (READ, 0x4001, 1, true),
            (PROGRAM, 0x4001, 1, true),
            (WRITE, 0xa005, 5, true),
            (READ, 0x4001, 0x8001, false),
            (WRITE, 0x4001, 1, false),
        ] {
            let mut c = Cart(|_: &[u8]| Ok(vec![op, offset as u8, (offset >> 8) as u8, 5]));
            assert_eq!(c.batch(op, &[(a, 5)]).is_ok(), ok)
        }
        let mut c = Cart(|_: &[u8]| Ok(vec![]));
        assert!(c.identify().is_err());
        assert!(c.rom(BANK, CAPACITY).is_err())
    }
    #[test]
    fn unfinished_erase_resets() {
        let mut reset = false;
        let mut program = false;
        let mut c = Cart(|req: &[u8]| {
            let mut r = req.to_vec();
            if req[0] == READ && req.len() == 8 {
                r[3] = 255;
                r[7] = 255
            }
            reset |= req.ends_with(&[WRITE, 0, 0, 0xf0]);
            program |= req[0] == PROGRAM;
            Ok(r)
        });
        assert!(c.flash(&fixture(0, 0, 0)).is_err());
        assert!(reset && !program)
    }
    #[test]
    fn save_readback_stops_and_disables() {
        let mut commands = vec![];
        let mut c = Cart(|req: &[u8]| {
            if req.len() == 4 {
                commands.push(req.to_vec())
            }
            Ok(req.to_vec())
        });
        assert!(c.save(Some(&[1; SAVE])).is_err());
        assert_eq!(
            commands,
            [[WRITE, 0, 0, 10], [WRITE, 0, 64, 0], [WRITE, 0, 0, 0]]
        )
    }
}
