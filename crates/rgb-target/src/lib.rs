//! Fixed-ROM scripts and monochrome Game Boy frame I/O.
#![no_std]

use core::ptr::{read_volatile, write_volatile};
use rgb_hal::{Cartridge, FrameIo, RomAddress, VideoAddress, VideoWrite};

pub struct FixedScript<'a> {
    bytes: &'a [u8],
    origin: u16,
}

impl<'a> FixedScript<'a> {
    /// Bind a script to its linked address in the fixed 16 KiB ROM window.
    pub fn linked(bytes: &'a [u8]) -> Option<Self> {
        let origin = u16::try_from(bytes.as_ptr() as usize).ok()?;
        let end = usize::from(origin).checked_add(bytes.len())?;
        (end <= 0x4000 && !bytes.is_empty()).then_some(Self { bytes, origin })
    }

    pub fn origin(&self) -> u16 {
        self.origin
    }
}

impl Cartridge for FixedScript<'_> {
    fn read_rom(&mut self, location: RomAddress) -> Option<u8> {
        if location.mapped_bank() != 0 || location.address() >= 0x4000 {
            return None;
        }
        let index = location.address().checked_sub(self.origin)?;
        self.bytes.get(usize::from(index)).copied()
    }

    fn read_rom_be_u16(&mut self, start: RomAddress) -> Result<u16, u16> {
        // linked() guarantees the entire slice lies in bank zero's fixed window.
        let address = start.address();
        let offset = address.checked_sub(self.origin).ok_or(address)?;
        match self.bytes.get(usize::from(offset)..) {
            Some([first, second, ..]) => Ok(u16::from_be_bytes([*first, *second])),
            Some([_]) => Err(address + 1),
            _ => Err(address),
        }
    }
}

const JOYP: *mut u8 = 0xff00 as *mut u8;
const LCDC: *const u8 = 0xff40 as *const u8;
const LY: *const u8 = 0xff44 as *const u8;

pub struct Dmg {
    joy: u8,
}

impl Dmg {
    /// Take exclusive ownership of the monochrome LCD and joypad registers.
    ///
    /// # Safety
    /// Call only on DMG-compatible hardware. The caller must own the MMIO
    /// registers and prevent interrupts or other code delaying a store across
    /// the VBlank deadline during `end_frame`.
    pub unsafe fn claim() -> Self {
        Self { joy: read_joypad() }
    }
}

fn direction_or_buttons(select: u8) -> u8 {
    unsafe {
        write_volatile(JOYP, select);
        read_volatile(JOYP);
        read_volatile(JOYP);
        !read_volatile(JOYP) & 0x0f
    }
}

fn read_joypad() -> u8 {
    let directions = direction_or_buttons(0x20);
    let buttons = direction_or_buttons(0x10);
    unsafe { write_volatile(JOYP, 0x30) };
    directions | buttons << 4
}

#[inline(never)]
#[export_name = "rgb_dmg_store_video"]
extern "C" fn store_video(address: u16, value: u8) {
    unsafe { write_volatile(address as *mut u8, value) }
}

impl FrameIo for Dmg {
    fn supports_video(&self, address: VideoAddress) -> bool {
        matches!(address.address(), 0x8000..=0x9fff | 0xfe00..=0xfe9f | 0xff40 | 0xff42..=0xff43 | 0xff47..=0xff4b)
    }

    fn joypad(&self) -> u8 {
        self.joy
    }

    fn end_frame(&mut self, writes: &[VideoWrite]) -> usize {
        // MMIO is owned for the adapter's lifetime. LY does not advance with LCD off.
        if unsafe { read_volatile(LCDC) } & 0x80 != 0 {
            while unsafe { read_volatile(LY) } >= 144 {}
            while unsafe { read_volatile(LY) } < 144 {}
        }
        let mut applied = 0;
        for write in writes {
            let address = write.address.address();
            if !self.supports_video(write.address) {
                break;
            }
            // Leave two scanlines of margin for the final SM83 store.
            if unsafe { read_volatile(LCDC) } & 0x80 != 0
                && !(144..152).contains(&unsafe { read_volatile(LY) })
            {
                break;
            }
            store_video(address, write.value);
            applied += 1;
        }
        self.joy = read_joypad();
        applied
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_operand_reads_report_the_first_unavailable_byte() {
        let mut script = FixedScript {
            bytes: &[0x12, 0x34],
            origin: 0x3ffe,
        };
        for bank in [0, 7] {
            for (address, expected) in [
                (0x3ffd, Err(0x3ffd)),
                (0x3ffe, Ok(0x1234)),
                (0x3fff, Err(0x4000)),
                (0x4000, Err(0x4000)),
                (0x7fff, Err(0x7fff)),
            ] {
                assert_eq!(
                    script.read_rom_be_u16(RomAddress::new(bank, address).unwrap()),
                    expected
                );
            }
        }
    }
}
