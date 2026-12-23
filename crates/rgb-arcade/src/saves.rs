//! Two independent 64-byte records per title. All multibyte values are
//! little-endian. Byte 63 is written only after the other 63 read back.
use crate::GameId;

const RECORD: usize = 64;
const VALID: u8 = 0xa5;
const VERSION: u8 = 1;
const PAYLOAD: usize = 9;
const CRC: usize = 59;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    Fresh,
    Open,
    Lit,
    Raven {
        realm: u8,
        runes: u8,
        lives: u8,
        flags: u8,
    },
}

pub const CHECKPOINT: u8 = 1;
pub const CONTINUED: u8 = 2;
pub const COMPLETE: u8 = 4;
pub const EXHAUSTED: u8 = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Blank,
    Resume,
    Damaged,
    Unsupported,
    WriteFailed,
}

#[derive(Clone, Copy)]
pub struct Save {
    pub status: Status,
    pub progress: Progress,
    game: GameId,
    generation: u32,
    slot: u8,
}

const fn table() -> [u32; 256] {
    let mut out = [0; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut bit = 0;
        while bit < 8 {
            c = (c >> 1) ^ if c & 1 != 0 { 0xedb88320 } else { 0 };
            bit += 1;
        }
        out[i] = c;
        i += 1;
    }
    out
}
static TABLE: [u32; 256] = table();

fn checksum(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in bytes {
        crc = (crc >> 8) ^ TABLE[(crc as u8 ^ b) as usize];
    }
    !crc
}

// The last 46 bytes of a v1 payload are always zero. Advancing the CRC
// across those bytes is linear over XOR. Precompute the contribution of
// each nibble to keep a mid-game rune pickup inside one LCD interval.
const fn padding_table() -> [[u32; 16]; 8] {
    let mut out = [[0; 16]; 8];
    let mut i = 0;
    while i < 128 {
        let mut value = ((i % 16) as u32) << (4 * (i / 16));
        let mut bit = 0;
        while bit < 8 * (CRC - 13) {
            value = (value >> 1) ^ if value & 1 == 0 { 0 } else { 0xedb88320 };
            bit += 1;
        }
        out[i / 16][i % 16] = value;
        i += 1;
    }
    out
}

static PADDING: [[u32; 16]; 8] = padding_table();

fn padded_checksum(bytes: &[u8; RECORD]) -> u32 {
    let crc = (!checksum(&bytes[..13])).to_le_bytes();
    let mut result = 0;
    for (i, b) in crc.into_iter().enumerate() {
        result ^= PADDING[2 * i][(b & 15) as usize] ^ PADDING[2 * i + 1][(b >> 4) as usize];
    }
    !result
}

fn encode(game: GameId, generation: u32, progress: Progress) -> [u8; RECORD] {
    let mut bytes = [0; RECORD];
    bytes[..4].copy_from_slice(&[b'R', b'G', VERSION, game as u8]);
    bytes[4..8].copy_from_slice(&generation.to_le_bytes());
    match progress {
        Progress::Fresh => (),
        Progress::Open | Progress::Lit => {
            bytes[8] = 1;
            bytes[PAYLOAD] = if progress == Progress::Open { 1 } else { 2 };
        }
        Progress::Raven {
            realm,
            runes,
            lives,
            flags,
        } => {
            bytes[8] = 4;
            bytes[PAYLOAD..PAYLOAD + 4].copy_from_slice(&[realm, runes, lives, flags]);
        }
    }
    let sum = padded_checksum(&bytes);
    bytes[CRC..63].copy_from_slice(&sum.to_le_bytes());
    bytes[63] = VALID;
    bytes
}

fn decode(game: GameId, b: &[u8; RECORD]) -> Result<(u32, Progress), Status> {
    if b.iter().all(|&v| v == 255) || b.iter().all(|&v| v == 0) {
        return Err(Status::Blank);
    }
    if b[..2] != *b"RG" || b[3] != game as u8 || b[63] != VALID {
        return Err(Status::Damaged);
    }
    if b[2] != VERSION {
        return Err(Status::Unsupported);
    }
    if b[CRC..63] != checksum(&b[..CRC]).to_le_bytes() {
        return Err(Status::Damaged);
    }
    if b[8] as usize > CRC - PAYLOAD || b[PAYLOAD + b[8] as usize..CRC].iter().any(|&v| v != 0) {
        return Err(Status::Damaged);
    }
    let generation = u32::from_le_bytes([b[4], b[5], b[6], b[7]]);
    let value = match (game, b[8], b[9]) {
        (_, 0, _) => Progress::Fresh,
        (GameId::Plate, 1, 1) => Progress::Open,
        (GameId::Lantern, 1, 2) => Progress::Lit,
        (GameId::Raven, 4, realm @ 0..=2) => {
            let (runes, lives, flags) = (b[10], b[11], b[12]);
            let max = [3, 15, 63][realm as usize];
            if runes > max
                || lives > 3
                || flags > 15
                || (flags & COMPLETE != 0 && (realm != 2 || lives == 0))
                || (flags & EXHAUSTED != 0 && lives != 0)
            {
                return Err(Status::Damaged);
            }
            Progress::Raven {
                realm,
                runes,
                lives,
                flags,
            }
        }
        _ => return Err(Status::Damaged),
    };
    Ok((generation, value))
}

/// Linear storage relative to the beginning of the game's 128-byte region.
trait Storage {
    fn read(&self, pos: usize) -> u8;
    fn write(&mut self, pos: usize, value: u8);
}

impl Save {
    pub fn blank(game: GameId) -> Self {
        Self {
            game,
            status: Status::Blank,
            progress: Progress::Fresh,
            generation: 0,
            slot: 1,
        }
    }

    fn scan(game: GameId, ram: &impl Storage) -> Self {
        let mut save = Self::blank(game);
        let mut found = false;
        for slot in 0..2 {
            let mut b = [0; RECORD];
            for (i, v) in b.iter_mut().enumerate() {
                *v = ram.read(slot * RECORD + i);
            }
            match decode(game, &b) {
                Err(Status::Unsupported) => {
                    save.status = Status::Unsupported;
                    save.progress = Progress::Fresh;
                    return save;
                }
                Err(Status::Damaged) if !found => save.status = Status::Damaged,
                Err(_) => (),
                Ok((generation, progress)) => {
                    if !found || (generation.wrapping_sub(save.generation) as i32) > 0 {
                        save.generation = generation;
                        save.slot = slot as u8;
                        save.progress = progress;
                        save.status = if progress == Progress::Fresh {
                            Status::Blank
                        } else {
                            Status::Resume
                        };
                        found = true;
                    }
                }
            }
        }
        save
    }

    fn commit(&mut self, ram: &mut impl Storage, progress: Progress) {
        if !matches!(self.status, Status::Blank | Status::Resume) || self.progress == progress {
            return;
        }
        let next = self.generation.wrapping_add(1);
        let data = encode(self.game, next, progress);
        let offset = (self.slot ^ 1) as usize * RECORD;
        ram.write(offset + 63, 0);
        if ram.read(offset + 63) != 0 {
            self.status = Status::WriteFailed;
            return;
        }
        for (i, &byte) in data[..63].iter().enumerate() {
            ram.write(offset + i, byte);
            if ram.read(offset + i) != byte {
                self.status = Status::WriteFailed;
                return;
            }
        }
        ram.write(offset + 63, VALID);
        if ram.read(offset + 63) != VALID {
            self.status = Status::WriteFailed;
            return;
        }
        self.slot ^= 1;
        self.generation = next;
        self.progress = progress;
        self.status = if progress == Progress::Fresh {
            Status::Blank
        } else {
            Status::Resume
        };
    }
}

#[cfg(arcade_save)]
mod cartridge {
    use super::*;

    struct Bank(*mut u8);

    impl Bank {
        // The launcher owns this single MBC5 bank. Interrupt code never
        // accesses it. Keep RAM enabled only for a bounded transaction.
        fn open(game: GameId) -> Self {
            unsafe {
                (0x4000 as *mut u8).write_volatile(0);
                (0x0001 as *mut u8).write_volatile(0x0a);
            }
            Self((0xa000 + (game as usize - 1) * 128) as *mut u8)
        }
    }
    impl Drop for Bank {
        fn drop(&mut self) {
            unsafe { (0x0001 as *mut u8).write_volatile(0) }
        }
    }
    impl Storage for Bank {
        fn read(&self, pos: usize) -> u8 {
            unsafe { self.0.wrapping_add(pos).read_volatile() }
        }
        fn write(&mut self, pos: usize, value: u8) {
            unsafe { self.0.wrapping_add(pos).write_volatile(value) }
        }
    }
    impl Save {
        pub fn load(game: GameId) -> Self {
            Self::scan(game, &Bank::open(game))
        }

        pub fn store(&mut self, progress: Progress) {
            if self.progress != progress {
                self.commit(&mut Bank::open(self.game), progress);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Memory([u8; 128], usize);
    impl Storage for Memory {
        fn read(&self, pos: usize) -> u8 {
            self.0[pos]
        }
        fn write(&mut self, pos: usize, value: u8) {
            if self.1 > 0 {
                self.0[pos] = value;
                self.1 -= 1;
            }
        }
    }

    #[test]
    fn standard_crc_and_power_loss_at_every_byte() {
        assert_eq!(checksum(b"123456789"), 0xcbf43926);
        for i in 0..(13 * 8) {
            let mut message = [0; RECORD];
            message[i / 8] = 1 << (i % 8);
            assert_eq!(padded_checksum(&message), checksum(&message[..CRC]));
        }
        let mut mem = Memory([255; 128], 65);
        let mut initial = Save::scan(GameId::Plate, &mem);
        initial.commit(&mut mem, Progress::Open);
        assert_eq!(&mem.0[..10], &[82, 71, 1, 2, 1, 0, 0, 0, 1, 1]);
        // Cross-check a complete record with the independent zlib CRC fixture.
        let mut golden = [0; RECORD];
        golden[..10].copy_from_slice(&[82, 71, 1, 2, 1, 0, 0, 0, 1, 1]);
        golden[59..].copy_from_slice(&[218, 23, 127, 217, 165]);
        assert_eq!(&mem.0[..RECORD], &golden);
        for cutoff in 0..=65 {
            let mut attempt = Memory(mem.0, cutoff);
            Save::scan(GameId::Plate, &attempt).commit(&mut attempt, Progress::Fresh);
            let state = Save::scan(GameId::Plate, &attempt);
            assert_eq!(
                state.progress,
                if cutoff == 65 {
                    Progress::Fresh
                } else {
                    Progress::Open
                }
            );
        }
    }

    #[test]
    fn generations_corruption_unknown_versions_and_identity() {
        let mut mem = Memory([255; 128], 65);
        mem.0[..64].copy_from_slice(&encode(GameId::Plate, u32::MAX, Progress::Open));
        let mut s = Save::scan(GameId::Plate, &mem);
        s.commit(&mut mem, Progress::Fresh);
        assert_eq!(Save::scan(GameId::Plate, &mem).status, Status::Blank);
        mem.0[80] ^= 1;
        assert_eq!(Save::scan(GameId::Plate, &mem).progress, Progress::Open);
        assert_eq!(Save::scan(GameId::Lantern, &mem).status, Status::Damaged);
        mem.0[66] = 2;
        let mut s = Save::scan(GameId::Plate, &mem);
        assert_eq!(s.status, Status::Unsupported);
        let mut locked = Memory(mem.0, 65);
        s.commit(&mut locked, Progress::Open);
        assert_eq!(locked.0, mem.0);
        let invalid = encode(
            GameId::Raven,
            1,
            Progress::Raven {
                realm: 1,
                lives: 2,
                runes: 63,
                flags: 0,
            },
        );
        assert_eq!(decode(GameId::Raven, &invalid), Err(Status::Damaged));
    }
}
