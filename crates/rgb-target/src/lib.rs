//! Fixed-ROM scripts and monochrome Game Boy frame I/O.
#![no_std]
#![cfg_attr(target_arch = "sm83", feature(asm_experimental_arch))]

use core::ptr::{read_volatile, write_volatile};
use rgb_hal::{Cartridge, FixedRom, FrameIo, RomAddress, VideoAddress, VideoWrite};

pub struct FixedScript<'a>(FixedRom<'a>);

impl<'a> FixedScript<'a> {
    /// Bind a script to its linked address in the fixed 16 KiB ROM window.
    pub fn linked(bytes: &'a [u8]) -> Option<Self> {
        if bytes.is_empty() {
            return None;
        }
        let origin = u16::try_from(bytes.as_ptr() as usize).ok()?;
        FixedRom::new(origin, bytes).map(Self)
    }

    pub fn origin(&self) -> u16 {
        self.0.origin()
    }
}

impl Cartridge for FixedScript<'_> {
    fn fixed_rom() -> Option<rgb_hal::FixedRomReader<Self>> {
        Some(|script| script.0)
    }

    fn read_rom(&mut self, location: RomAddress) -> Option<u8> {
        self.0.tail(location.address()).first().copied()
    }

    fn read_rom_be_u16(&mut self, start: RomAddress) -> Result<u16, u16> {
        let address = start.address();
        match self.0.tail(address) {
            [first, second, ..] => Ok(u16::from_be_bytes([*first, *second])),
            [_] => Err(address + 1),
            [] => Err(address),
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
    /// Take exclusive ownership of the monochrome LCD, joypad, audio and cartridge registers.
    ///
    /// # Safety
    /// Call only on DMG-compatible hardware. The caller must own the MMIO
    /// registers and prevent interrupts or other code delaying a store across
    /// the VBlank deadline during `end_frame`.
    pub unsafe fn claim() -> Self {
        // A Color-only starter boots with white palette RAM. Set grayscale
        // palette zero for backgrounds and objects before the first upload.
        // Hybrid starters retain the monochrome path on a DMG.
        #[cfg(rgb_starter_gbc)]
        if read_volatile(0x143 as *const u8) == 0xc0 || read_volatile(0xff4f as *const u8) != 0xff {
            if read_volatile(LCDC) & 0x80 != 0 {
                while read_volatile(LY) >= 144 {}
                while read_volatile(LY) < 144 {}
                write_volatile(LCDC.cast_mut(), 0);
            }
            for index in [0xff68u16, 0xff6a] {
                write_volatile(index as *mut u8, 0x80);
                for level in [31u16, 21, 10, 0] {
                    for b in (level * 0x421).to_le_bytes() {
                        write_volatile((index + 1) as *mut u8, b);
                    }
                }
            }
        }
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
        // VideoAddress already excludes unmapped registers. Only CGB
        // registers lie above the last DMG register (WX).
        address.address() <= 0xff4b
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
        let mut pending = writes;
        while let Some((write, rest)) = pending.split_first() {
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
            pending = rest;
            applied += 1;
        }
        self.joy = read_joypad();
        applied
    }
}

/// Video adapter for scrolling games. Validate up to 16 destinations before
/// VBlank. The original adapter handles LCD transitions and larger batches.
pub struct ScrollingDmg(Dmg);

impl Dmg {
    /// Opt into short prevalidated video batches for a scrolling game.
    pub fn for_scrolling(self) -> ScrollingDmg {
        ScrollingDmg(self)
    }
}

impl FrameIo for ScrollingDmg {
    fn supports_video(&self, address: VideoAddress) -> bool {
        self.0.supports_video(address)
    }

    fn joypad(&self) -> u8 {
        self.0.joypad()
    }

    fn end_frame(&mut self, writes: &[VideoWrite]) -> usize {
        if writes.len() > 16
            || unsafe { read_volatile(LCDC) } & 0x80 == 0
            || writes
                .iter()
                .any(|w| w.address.address() == 0xff40 || !self.supports_video(w.address))
        {
            return self.0.end_frame(writes);
        }
        let remaining = self.transfer(writes);
        self.0.joy = read_joypad();
        writes.len() - remaining
    }
}

impl ScrollingDmg {
    // Keep the cursor and remaining count in registers on SM83. Return
    // the suffix length so no second counter lives across the loop.
    #[inline(never)]
    fn transfer(&mut self, mut pending: &[VideoWrite]) -> usize {
        // The claim excludes interrupt handlers and the batch cannot switch
        // the LCD off. Keep the same two-scanline margin before every store.
        while unsafe { read_volatile(LY) } >= 144 {}
        while unsafe { read_volatile(LY) } < 144 {}
        while let Some((write, rest)) = pending.split_first() {
            if !(144..152).contains(&unsafe { read_volatile(LY) }) {
                break;
            }
            // SAFETY: the adapter owns MMIO and validated every destination
            // above. Inline the store to keep the slice cursor in registers.
            unsafe { write_volatile(write.address.address() as *mut u8, write.value) };
            pending = rest;
        }
        pending.len()
    }
}

impl rgb_hal::GameIo for ScrollingDmg {
    fn pulse(&mut self, period: u16, envelope: u8) {
        self.0.pulse(period, envelope);
    }
    fn read_slot(&mut self, second: bool) -> [u8; 10] {
        self.0.read_slot(second)
    }
    fn write_slot(&mut self, second: bool, data: &[u8; 10]) -> bool {
        self.0.write_slot(second, data)
    }
}

/// MBC5 cartridge ROM accessed through the pinned GBDK 8-bit bank convention.
#[cfg(target_arch = "sm83")]
pub struct Mbc5Rom {
    bank_shadow: *mut u8,
    banks: u16,
    color: bool,
    native_music: bool,
    work_ram: Option<&'static mut [u8]>,
}

#[cfg(target_arch = "sm83")]
impl Mbc5Rom {
    /// Enable calls to original hUGETracker routines linked into this cartridge.
    ///
    /// # Safety
    /// All routine table entries reachable from song data must be trusted
    /// SM83 code with the hUGE ABI. Exclude mapper-changing interrupts and
    /// nested playback while a routine is executing.
    pub unsafe fn with_native_music_routines(mut self) -> Self {
        self.native_music = true;
        self
    }
    pub fn with_color_hardware(mut self, color: bool) -> Self {
        self.color = color;
        self
    }
    /// Map game-owned WRAM at its linked CPU address for GBVM memory operands.
    pub fn with_work_ram(mut self, ram: &'static mut [u8]) -> Option<Self> {
        let addr = ram.as_ptr() as usize;
        if addr < 0xc000 || addr.checked_add(ram.len())? > 0xe000 {
            return None;
        }
        self.work_ram = Some(ram);
        Some(self)
    }

    fn ram_offset(&self, address: u16) -> Option<usize> {
        let ram = self.work_ram.as_ref()?;
        usize::from(address).checked_sub(ram.as_ptr() as usize)
    }

    /// # Safety
    /// The caller owns the mapper and the linked GBDK bank shadow for the
    /// adapter's lifetime. Its code and callers must be in fixed ROM during
    /// reads, with mapper-changing interrupts excluded. The high bank bit
    /// must be clear. Pass the bank count from the linked cartridge header.
    pub unsafe fn claim(bank_shadow: u16, banks: u16) -> Option<Self> {
        if !(2..=256).contains(&banks) || !(0xff80..=0xfffe).contains(&bank_shadow) {
            return None;
        }
        Some(Self {
            bank_shadow: bank_shadow as *mut u8,
            banks,
            work_ram: None,
            color: false,
            native_music: false,
        })
    }
}

#[cfg(target_arch = "sm83")]
#[inline(never)]
#[no_mangle]
extern "C" fn rgb_sgb_pulse(lines: u8) {
    unsafe {
        write_volatile(0xff00 as *mut u8, lines);
    }
}

#[cfg(target_arch = "sm83")]
impl Cartridge for Mbc5Rom {
    fn sgb_packet(&mut self, packet: &[u8; 16]) -> bool {
        rgb_sgb_pulse(0);
        rgb_sgb_pulse(0x30);
        for &byte in packet {
            for bit in 0..8 {
                rgb_sgb_pulse(if byte & (1 << bit) == 0 { 0x20 } else { 0x10 });
                rgb_sgb_pulse(0x30);
            }
        }
        rgb_sgb_pulse(0x20);
        rgb_sgb_pulse(0x30);
        // Give the SNES over four 60-Hz frames to process each packet.
        // DIV continues ticking when the LCD is off. KEY1 selects double speed.
        let double_speed = self.color && unsafe { read_volatile(0xff4d as *const u8) } & 128 != 0;
        for _ in 0..if double_speed { 10 } else { 5 } {
            let start = unsafe { read_volatile(0xff04 as *const u8) };
            while unsafe { read_volatile(0xff04 as *const u8) }.wrapping_sub(start) < 224 {}
        }
        true
    }
    fn music_routine(&mut self, bank: u8, address: u16, tick: u8, channel: u8, param: u8) -> bool {
        if !self.native_music || address == 0 || address >= 0x8000 || u16::from(bank) >= self.banks
        {
            return false;
        }
        unsafe {
            core::ptr::write_volatile(core::ptr::addr_of_mut!(rgb_music_target), address);
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!(rgb_music_args),
                [tick, channel, param],
            );
            self.code_banks().unwrap().run(bank, || rgb_music_call());
        }
        true
    }
    fn serial_start(&mut self, byte: u8, internal: bool) -> bool {
        unsafe {
            write_volatile(0xff02 as *mut u8, u8::from(internal));
            write_volatile(0xff01 as *mut u8, byte);
            write_volatile(0xff02 as *mut u8, 128 | u8::from(internal));
        }
        true
    }
    fn serial_exchange(&mut self, byte: u8) -> Option<u8> {
        unsafe {
            write_volatile(0xff01 as *mut u8, byte);
            write_volatile(0xff02 as *mut u8, 0x81);
            while read_volatile(0xff02 as *const u8) & 0x80 != 0 {}
            Some(read_volatile(0xff01 as *const u8))
        }
    }
    fn serial_interrupt(&mut self, enabled: bool) -> Option<bool> {
        unsafe {
            let ie = 0xffff as *mut u8;
            let previous = read_volatile(ie);
            write_volatile(ie, (previous & !8) | (u8::from(enabled) << 3));
            Some(previous & 8 != 0)
        }
    }
    fn modal_input(&mut self) -> Option<u8> {
        let port = 0xff00 as *mut u8;
        unsafe {
            write_volatile(port, 0x20);
            read_volatile(port);
            let directions = !read_volatile(port) & 15;
            write_volatile(port, 0x10);
            for _ in 0..4 {
                read_volatile(port);
            }
            let buttons = !read_volatile(port) & 15;
            write_volatile(port, 0x30);
            Some(directions | (buttons << 4))
        }
    }
    fn wait_vblank(&mut self) -> bool {
        if unsafe { read_volatile(LCDC) } & 0x80 != 0 {
            while unsafe { read_volatile(LY) } >= 144 {}
            while unsafe { read_volatile(LY) } < 144 {}
        }
        true
    }
    fn color_hardware(&self) -> bool {
        self.color
    }
    fn read_vram(&mut self, bank: u8, address: u16) -> Option<u8> {
        if !(0x8000..0xa000).contains(&address) || bank > u8::from(self.color) {
            return None;
        }
        unsafe {
            if self.color {
                write_volatile(0xff4f as *mut u8, bank);
            }
            while read_volatile(0xff41 as *const u8) & 2 != 0 {}
            let value = read_volatile(address as *const u8);
            if self.color {
                write_volatile(0xff4f as *mut u8, 0);
            }
            Some(value)
        }
    }
    fn write_vram(&mut self, bank: u8, address: u16, value: u8) -> bool {
        if !(0x8000..0xa000).contains(&address) || bank > u8::from(self.color) {
            return false;
        }
        unsafe {
            if self.color {
                write_volatile(0xff4f as *mut u8, bank);
            }
            while read_volatile(0xff41 as *const u8) & 2 != 0 {}
            write_volatile(address as *mut u8, value);
            if self.color {
                write_volatile(0xff4f as *mut u8, 0);
            }
        }
        true
    }
    fn code_banks(&self) -> Option<rgb_hal::CodeBanks> {
        Some(unsafe { rgb_hal::CodeBanks::claim(self.bank_shadow) })
    }
    fn debug_break(&mut self, wait_for_vblank: bool) -> bool {
        if wait_for_vblank {
            self.wait_vblank();
        }
        unsafe {
            core::arch::asm!("ld b, b", options(nostack, preserves_flags));
        }
        true
    }
    fn read_memory(&mut self, address: u16) -> Option<u8> {
        match address {
            0x8000..=0xbfff | 0xfe00..=0xfe9f | 0xff00..=0xff7f => {
                Some(unsafe { read_volatile(address as *const u8) })
            }
            _ => self
                .work_ram
                .as_ref()?
                .get(self.ram_offset(address)?)
                .copied(),
        }
    }
    fn write_memory(&mut self, address: u16, value: u8) -> bool {
        match address {
            0x8000..=0xbfff
            | 0xfe00..=0xfe9f
            | 0xff10..=0xff45
            | 0xff47..=0xff4b
            | 0xff68..=0xff6b => {
                unsafe {
                    if matches!(address, 0xff69 | 0xff6b) {
                        while read_volatile(0xff41 as *const u8) & 2 != 0 {}
                    }
                    write_volatile(address as *mut u8, value)
                };
                true
            }
            _ => {
                let Some(offset) = self.ram_offset(address) else {
                    return false;
                };
                let Some(slot) = self.work_ram.as_mut().and_then(|ram| ram.get_mut(offset)) else {
                    return false;
                };
                *slot = value;
                true
            }
        }
    }

    fn select_ram(&mut self, bank: u8) -> bool {
        unsafe { write_volatile(0x4000 as *mut u8, bank) };
        true
    }
    fn latch_rtc(&mut self) -> bool {
        unsafe {
            write_volatile(0x6000 as *mut u8, 0);
            write_volatile(0x6000 as *mut u8, 1);
        }
        true
    }
    fn read_ram_port(&self) -> Option<u8> {
        Some(unsafe { read_volatile(0xa000 as *const u8) })
    }
    fn write_ram_port(&mut self, value: u8) -> bool {
        unsafe { write_volatile(0xa000 as *mut u8, value) };
        true
    }
    fn read_register(&self, register: rgb_hal::Register) -> Option<u8> {
        Some(unsafe { read_volatile(register as u16 as *const u8) })
    }
    fn write_register(&mut self, register: rgb_hal::Register, value: u8) -> bool {
        unsafe { write_volatile(register as u16 as *mut u8, value) };
        true
    }
    #[inline(always)]
    fn fixed_operands<const N: usize>(&self, address: u16) -> Option<[u8; N]> {
        if address == 0 || address >= 0x4000 || N > usize::from(0x4000 - address) {
            return None;
        }
        // The MBC5 lower window always maps bank zero. Byte arrays have
        // alignment one, and the entire block is within that window.
        Some(unsafe { read_volatile(address as *const [u8; N]) })
    }

    #[inline(always)]
    fn read_rom_be_u16(&mut self, start: RomAddress) -> Result<u16, u16> {
        let address = start.address();
        if address < 0x3fff {
            unsafe {
                Ok(u16::from_be_bytes([
                    read_volatile(address as *const u8),
                    read_volatile((address + 1) as *const u8),
                ]))
            }
        } else {
            self.read_banked_word(start)
        }
    }

    #[inline(always)]
    fn read_rom(&mut self, location: RomAddress) -> Option<u8> {
        if location.address() < 0x4000 {
            Some(unsafe { read_volatile(location.address() as *const u8) })
        } else {
            self.read_banked_byte(location)
        }
    }
}

#[cfg(target_arch = "sm83")]
impl Mbc5Rom {
    // Execute mapper changes from the fixed ROM window.
    #[inline(never)]
    #[link_section = ".text.rrt0"]
    fn read_banked_word(&mut self, start: RomAddress) -> Result<u16, u16> {
        let address = start.address();
        let next = address + 1;
        // At a window edge the next byte can select another bank or
        // fault. Preserve the first read and its error before checking it.
        if address == 0x3fff || address == 0x7fff {
            let first = self.read_rom(start).ok_or(address)?;
            let second = RomAddress::new(start.requested_bank(), next)
                .and_then(|loc| self.read_rom(loc))
                .ok_or(next)?;
            return Ok(u16::from_be_bytes([first, second]));
        }
        let bank = start.mapped_bank();
        if u16::from(bank) >= self.banks {
            return Err(address);
        }
        unsafe {
            let saved = read_volatile(self.bank_shadow);
            write_volatile(0x2000 as *mut u8, bank);
            let hi = read_volatile(address as *const u8);
            let lo = read_volatile(next as *const u8);
            write_volatile(0x2000 as *mut u8, saved);
            Ok(u16::from_be_bytes([hi, lo]))
        }
    }

    #[inline(never)]
    #[link_section = ".text.rrt0"]
    fn read_banked_byte(&mut self, location: RomAddress) -> Option<u8> {
        let bank = location.mapped_bank();
        if u16::from(bank) >= self.banks {
            return None;
        }
        unsafe {
            let saved = read_volatile(self.bank_shadow);
            write_volatile(0x2000 as *mut u8, bank);
            let value = read_volatile(location.address() as *const u8);
            write_volatile(0x2000 as *mut u8, saved);
            Some(value)
        }
    }
}

#[cfg(target_arch = "sm83")]
#[no_mangle]
static mut rgb_music_target: u16 = 0;
#[cfg(target_arch = "sm83")]
#[no_mangle]
static mut rgb_music_args: [u8; 3] = [0; 3];
#[cfg(target_arch = "sm83")]
extern "C" {
    fn rgb_music_call();
}
#[cfg(target_arch = "sm83")]
core::arch::global_asm!(
    r#"
.section .text.rgb_music_call, "ax"
.globl _rgb_music_call
_rgb_music_call:
    push bc
    push de
    ld hl, _rgb_music_args
    ld a, (hl+)
    ld d, (hl)
    inc hl
    ld e, (hl)
    ld b, d
    ld c, e
    push af
    ld hl, _rgb_music_target
    ld a, (hl+)
    ld h, (hl)
    ld l, a
    pop af
    or a
    rst 0x20
    pop de
    pop bc
    ret
"#
);

fn battery_slot(second: bool) -> Option<*mut u8> {
    // MBC5 with a single 8 KiB RAM bank. Do not touch other mappers.
    unsafe {
        if read_volatile(0x147 as *const u8) != 0x1b || read_volatile(0x149 as *const u8) != 2 {
            return None;
        }
        write_volatile(0x1000 as *mut u8, 0x0a);
        write_volatile(0x4000 as *mut u8, 0);
    }
    Some(if second { 0xa010 } else { 0xa000 } as *mut u8)
}

impl rgb_hal::GameIo for Dmg {
    fn pulse(&mut self, period: u16, envelope: u8) {
        unsafe {
            write_volatile(0xff26 as *mut u8, 0x80);
            write_volatile(0xff24 as *mut u8, 0x77);
            let pan = 0xff25 as *mut u8;
            write_volatile(pan, read_volatile(pan) | 0x22);
            write_volatile(0xff16 as *mut u8, 0x80);
            write_volatile(0xff17 as *mut u8, envelope);
            write_volatile(0xff18 as *mut u8, period as u8);
            write_volatile(0xff19 as *mut u8, 0x80 | ((period >> 8) as u8 & 7));
        }
    }

    fn read_slot(&mut self, second: bool) -> [u8; 10] {
        let mut data = [0xff; 10];
        if let Some(slot) = battery_slot(second) {
            unsafe {
                for (i, byte) in data.iter_mut().enumerate() {
                    *byte = read_volatile(slot.wrapping_add(i));
                }
                write_volatile(0x1000 as *mut u8, 0);
            }
        }
        data
    }

    fn write_slot(&mut self, second: bool, data: &[u8; 10]) -> bool {
        let Some(slot) = battery_slot(second) else {
            return false;
        };
        unsafe {
            write_volatile(slot, 0);
            for (i, &byte) in data.iter().enumerate().skip(1) {
                write_volatile(slot.wrapping_add(i), byte);
            }
            write_volatile(slot, data[0]);
            write_volatile(0x1000 as *mut u8, 0);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dmg_accepts_only_monochrome_video_addresses() {
        let dmg = Dmg { joy: 0 };
        for raw in 0..=u16::MAX {
            let supported = VideoAddress::new(raw).is_some_and(|a| dmg.supports_video(a));
            assert_eq!(
                supported,
                matches!(raw, 0x8000..=0x9fff | 0xfe00..=0xfe9f | 0xff40 | 0xff42..=0xff43 | 0xff47..=0xff4b),
                "address {raw:#06x}"
            );
        }
    }

    #[test]
    fn fixed_rom_rejects_out_of_window_ranges() {
        assert!(FixedRom::new(0x3fff, &[1]).is_some());
        assert!(FixedRom::new(0x3fff, &[1, 2]).is_none());
        assert!(FixedRom::new(0x4000, &[]).is_none());
        assert!(FixedRom::new(0xffff, &[1]).is_none());
        assert!(FixedRom::new(0, &[0; 0x4001]).is_none());
    }

    #[test]
    fn fixed_byte_reads_are_confined_to_the_linked_slice() {
        for origin in [0, 0x1234, 0x3ffe] {
            let bytes = &[0x12, 0x34];
            let mut script = FixedScript(FixedRom::new(origin, bytes).unwrap());
            let read = FixedScript::fixed_rom().expect("immutable fixed script");
            assert_eq!(read(&script).bytes(), bytes);
            assert_eq!(read(&script).tail(origin), bytes);
            assert_eq!(read(&script).tail(origin + 1), &[0x34]);
            for address in [origin.wrapping_sub(1), origin + 2, 0x4000, 0xffff] {
                assert!(read(&script).tail(address).is_empty());
            }
            for address in 0u16..0x8000 {
                let expected = address
                    .checked_sub(origin)
                    .and_then(|index| bytes.get(usize::from(index)).copied());
                for bank in [0, 7] {
                    let location = RomAddress::new(bank, address).unwrap();
                    assert_eq!(script.read_rom(location), expected);
                }
            }
        }
    }

    #[test]
    fn fixed_operand_reads_report_the_first_unavailable_byte() {
        let mut script = FixedScript(FixedRom::new(0x3ffe, &[0x12, 0x34]).unwrap());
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
