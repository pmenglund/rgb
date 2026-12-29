use crate::{apu::Apu, cartridge::Cartridge, lcd::Lcd, timing::Timer};

const MAX_TRANSFERS: usize = 6;
pub(crate) const MAX_INSTRUCTION_CYCLES: u64 = MAX_TRANSFERS as u64 * 4;

/// Instructions take at most six machine cycles. Save reads only when close
/// enough to a requested stop to split an instruction. Resumption replays
/// prior reads and suppresses prior writes, idle cycles and interrupt acks.
#[derive(Default)]
struct Transfers {
    reads: [u8; MAX_TRANSFERS],
    cursor: usize,
    previous: usize,
    limit: usize,
}

impl Transfers {
    fn live(&mut self) -> bool {
        if self.limit == 0 {
            return true;
        }
        self.cursor += 1;
        assert!(
            self.cursor <= MAX_TRANSFERS,
            "SM83 instruction exceeded cycle bound"
        );
        self.cursor > self.previous && self.cursor <= self.limit
    }
}

pub(crate) struct Bus {
    pub cart: Cartridge,
    #[cfg(test)]
    pub flat_ram: Option<Box<[u8]>>,
    #[cfg(test)]
    pub transfers: Vec<(u64, u16, u16, u8)>,
    pub cycles: u64,
    pub buttons: u8,
    pub interrupt_flags: u8,
    pub interrupt_enable: u8,
    select: u8,
    timer: Timer,
    pub apu: Apu,
    vram: Box<[u8; 8192]>,
    wram: Box<[u8]>,
    oam: [u8; 160],
    dma: Option<u16>,
    hram: [u8; 127],
    pub lcd: Lcd,
    pub watch: Option<crate::watch::Watch>,
    transfers_in_flight: Transfers,
}

impl Bus {
    pub fn new(cart: Cartridge) -> Self {
        let cgb = cart.cgb;
        Self {
            cart,
            #[cfg(test)]
            flat_ram: None,
            #[cfg(test)]
            transfers: Vec::new(),
            cycles: 0,
            buttons: 0,
            select: 0,
            interrupt_flags: 1,
            interrupt_enable: 0,
            timer: Timer::new(),
            apu: Apu::new(cgb),
            vram: Box::new([0; 8192]),
            wram: vec![0; if cgb { 32768 } else { 8192 }].into_boxed_slice(),
            oam: [0; 160],
            dma: None,
            hram: [0; 127],
            lcd: Lcd::new(cgb),
            watch: None,
            transfers_in_flight: Transfers::default(),
        }
    }

    pub fn begin_instruction(&mut self, budget: u64) {
        let dots = self.dots_per_cycle();
        let t = &mut self.transfers_in_flight;
        t.limit = t.previous + (budget / dots) as usize;
        t.cursor = 0;
    }

    pub fn finish_instruction(&mut self) -> bool {
        let t = &mut self.transfers_in_flight;
        if t.cursor > t.limit {
            t.previous = t.limit;
            false
        } else {
            *t = Transfers::default();
            true
        }
    }

    pub fn acknowledge(&mut self, index: u16) {
        if self.transfers_in_flight.previous == 0 {
            self.interrupt_flags &= !(1 << index);
            if index == 0 {
                self.lcd.interrupts += 1;
                self.lcd.last_irq_line = Some(self.lcd.read(0xff44));
            }
        }
    }

    pub fn tick(&mut self) {
        if self.transfers_in_flight.live() {
            self.clock();
        }
    }

    pub fn dots_per_cycle(&self) -> u64 {
        if self.lcd.color.as_ref().is_some_and(|c| c.double) {
            2
        } else {
            4
        }
    }

    pub fn switch_speed(&mut self) -> bool {
        if let Some(c) = self.lcd.color.as_mut().filter(|c| c.speed_armed) {
            c.speed_armed = false;
            c.switching = 2050;
            true
        } else {
            false
        }
    }

    // In both speed modes the session clock measures LCD dots. A VRAM
    // transfer takes 32 dots per block. Stall in bounded machine cycles.
    pub fn halt_tick(&mut self) {
        self.tick();
        if let Some(color) = &mut self.lcd.color {
            color.transfer.skip_hblank();
        }
    }

    #[inline]
    pub fn stall(&mut self) -> bool {
        let Some(color) = &self.lcd.color else {
            return false;
        };
        if color.switching > 0 {
            self.clock();
            let color = self.lcd.color.as_mut().unwrap();
            color.switching -= 1;
            if color.switching == 0 {
                color.double = !color.double;
            }
        } else if color.transfer.stalled() {
            for _ in 0..self.dots_per_cycle() / 2 {
                let (src, dst) = self.lcd.color.as_mut().unwrap().transfer.next();
                let value = self.peek(src);
                self.video_mut()[dst] = value;
            }
            self.clock();
        } else {
            return false;
        }
        true
    }

    fn video_mut(&mut self) -> &mut [u8; 8192] {
        match self.lcd.color.as_mut() {
            Some(c) if c.bank != 0 => &mut c.vram,
            _ => &mut self.vram,
        }
    }

    fn work_index(&self, address: u16) -> usize {
        let offset = address as usize & 0x1fff;
        if offset < 4096 {
            return offset;
        }
        let bank = self.lcd.color.as_ref().map_or(1, |c| c.wram.max(1));
        (offset & 4095) + 4096 * usize::from(bank)
    }

    #[inline]
    fn clock(&mut self) {
        let dots = self.dots_per_cycle();
        self.cycles += dots;
        if let Some(src) = self.dma {
            let offset = src as u8 as usize;
            self.oam[offset] = self.peek(src);
            self.dma = (offset < 159).then_some(src + 1);
        }
        self.interrupt_flags |= self.lcd.tick(&self.vram, &self.oam, dots as u32);
        self.apu.tick(dots as u32);
        if !self.lcd.color.as_ref().is_some_and(|c| c.switching != 0) {
            let bit = if dots == 2 { 32 } else { 16 };
            let old = self.timer.read(0xff04);
            if self.timer.tick() {
                self.interrupt_flags |= 4;
            }
            if old & !self.timer.read(0xff04) & bit != 0 {
                self.apu.sequence();
            }
        }
    }

    pub fn reset_divider(&mut self) {
        let bit = if self.dots_per_cycle() == 2 { 32 } else { 16 };
        if self.timer.read(0xff04) & bit != 0 {
            self.apu.sequence();
        }
        self.timer.write(0xff04, 0);
    }

    pub fn pending(&self) -> u8 {
        self.interrupt_enable & self.interrupt_flags & 31
    }

    fn joyp(&self) -> u8 {
        let mut pins = 0x0f;
        if self.select & 0x10 == 0 {
            pins &= !self.buttons;
        }
        if self.select & 0x20 == 0 {
            pins &= !(self.buttons >> 4);
        }
        0xc0 | self.select | pins
    }

    fn joypad(&mut self, select: u8, buttons: u8) {
        let old = self.joyp();
        self.select = select & 0x30;
        self.buttons = buttons;
        if old & !self.joyp() & 15 != 0 {
            self.interrupt_flags |= 0x10;
        }
    }

    pub fn set_buttons(&mut self, buttons: u8) {
        self.joypad(self.select, buttons);
    }

    fn video(&self) -> &[u8; 8192] {
        match &self.lcd.color {
            Some(c) if c.bank != 0 => &c.vram,
            _ => &self.vram,
        }
    }

    pub fn peek_slice(&self, address: u16, len: usize) -> Option<&[u8]> {
        let start = usize::from(address);
        #[cfg(test)]
        if let Some(ram) = &self.flat_ram {
            return ram[start..].get(..len);
        }
        let tail = match address {
            0..=0x7fff => self.cart.mapped_bank_tail(address),
            0x8000..=0x9fff => &self.video()[start - 0x8000..],
            0xa000..=0xbfff => self.cart.mapped_ram_tail(address),
            0xc000..=0xfdff => {
                let offset = self.work_index(address);
                let remaining = (0x1000 - (start & 0xfff)).min(0xfe00 - start);
                &self.wram[offset..offset + remaining]
            }
            _ => return None,
        };
        tail.get(..len)
    }

    pub fn peek(&self, address: u16) -> u8 {
        #[cfg(test)]
        if let Some(ram) = &self.flat_ram {
            return ram[address as usize];
        }
        match address {
            0..=0x7fff => self.cart.read(address),
            0x8000..=0x9fff => self.video()[address as usize & 0x1fff],
            0xa000..=0xbfff => self.cart.mapped_ram_tail(address)[0],
            0xc000..=0xfdff => self.wram[self.work_index(address)],
            0xfe00..=0xfe9f => self.oam[address as usize - 0xfe00],
            0xff00 => self.joyp(),
            0xff04..=0xff07 => self.timer.read(address),
            0xff0f => self.interrupt_flags | 0xe0,
            0xff10..=0xff3f | 0xff76..=0xff77 => self.apu.read(address),
            0xff40..=0xff4b => self.lcd.read(address),
            0xff4c..=0xff7f => self
                .lcd
                .color
                .as_ref()
                .map_or(0xff, |c| c.read(address, self.lcd.mode())),
            0xff80..=0xfffe => self.hram[address as usize - 0xff80],
            0xffff => self.interrupt_enable,
            _ => 0xff,
        }
    }

    #[inline]
    pub fn read(&mut self, address: u16) -> u8 {
        let t = &mut self.transfers_in_flight;
        if !t.live() {
            return t.reads[t.cursor - 1];
        }
        let dma_source = self.dma;
        self.clock();
        #[cfg(test)]
        if let Some(ram) = &self.flat_ram {
            let value = ram[address as usize];
            self.transfers.push((self.cycles, 1, address, value));
            return value;
        }
        // Instruction fetches usually need only the mapped ROM. With OAM
        // DMA active even ROM access still needs the bus arbitration below.
        let value = if address < 0x8000 && dma_source.is_none() {
            self.cart.read(address)
        } else {
            self.read_mapped(address, dma_source)
        };
        let t = &mut self.transfers_in_flight;
        if t.limit != 0 {
            t.reads[t.cursor - 1] = value;
        }
        value
    }

    // Keep memory arbitration out of the common ROM fetch path. DMA
    // eligibility is determined at the start of the transfer, before clock().
    #[inline(never)]
    fn read_mapped(&self, address: u16, dma_source: Option<u16>) -> u8 {
        if self.blocked(address, dma_source) {
            0xff
        } else {
            self.peek(address)
        }
    }

    fn blocked(&self, address: u16, dma_source: Option<u16>) -> bool {
        if let Some(src) = dma_source {
            // CGB permits CPU access to the opposite cartridge/WRAM bus.
            let opposite = self.cart.cgb
                && matches!((src,address),
                (0xc000..=0xdfff,0..=0x7fff | 0xa000..=0xbfff) |
                (0..=0x7fff | 0xa000..=0xbfff,0xc000..=0xfdff));
            if !opposite && !(0xff80..=0xfffe).contains(&address) && address != 0xff46 {
                return true;
            }
        }
        match address {
            0x8000..=0x9fff => self.lcd.mode() == 3,
            0xfe00..=0xfe9f => self.lcd.mode() >= 2,
            _ => false,
        }
    }

    #[inline]
    fn observe_write(&mut self, address: u16, value: u8) {
        if let Some(watch) = &mut self.watch {
            if (watch.first..watch.end).contains(&address) {
                if watch.writes.events.len() >= 1024 {
                    watch.writes.overflow = true;
                } else {
                    watch.writes.events.push(crate::Write {
                        frame: self.lcd.frames + 1,
                        cycle: self.cycles,
                        mode: self.lcd.mode(),
                        line: self.lcd.read(0xff44),
                        address,
                        value,
                    });
                }
            }
        }
    }

    pub fn write(&mut self, address: u16, value: u8) {
        if !self.transfers_in_flight.live() {
            return;
        }
        let dma_source = self.dma;
        self.clock();
        #[cfg(test)]
        if let Some(ram) = &mut self.flat_ram {
            self.transfers.push((self.cycles, 2, address, value));
            ram[address as usize] = value;
            return;
        }
        if self.blocked(address, dma_source) {
            return;
        }
        match address {
            0..=0x7fff | 0xa000..=0xbfff => self.cart.write(address, value),
            0x8000..=0x9fff => self.video_mut()[address as usize & 0x1fff] = value,
            0xc000..=0xfdff => {
                let index = self.work_index(address);
                self.wram[index] = value;
                self.observe_write(0xc000 | (address & 0x1fff), value);
            }
            0xfe00..=0xfe9f => self.oam[address as usize - 0xfe00] = value,
            0xff00 => self.joypad(value, self.buttons),
            0xff04 => self.reset_divider(),
            0xff05..=0xff07 => self.timer.write(address, value),
            0xff10..=0xff3f => {
                self.observe_write(address, value);
                self.apu.write(address, value);
            }
            0xff0f => self.interrupt_flags = value & 31,
            0xff46 => {
                self.lcd.write(address, value);
                let page = if value >= 0xe0 { value - 0x20 } else { value };
                self.dma = Some(u16::from(page) << 8);
            }
            0xff40..=0xff4b => self.interrupt_flags |= self.lcd.write(address, value),
            0xff4c..=0xff7f => {
                let mode = self.lcd.mode();
                if let Some(c) = &mut self.lcd.color {
                    c.write(address, value, mode);
                }
            }
            0xff80..=0xfffe => self.hram[address as usize - 0xff80] = value,
            0xffff => self.interrupt_enable = value,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Machine, DMG_ENTRY};

    fn color_bus() -> super::Bus {
        let mut rom = vec![0; 32768];
        rom[0x143] = 0xc0;
        rom[0x14d] = 0x27;
        Machine::load(rom, crate::CGB_ENTRY).unwrap().bus
    }

    #[test]
    fn borrowed_pages_match_peek_across_bank_switches_and_echo_ram() {
        let mut rom = vec![0; 131072];
        rom[0x143] = 0xc0;
        rom[0x147] = 0x19;
        rom[0x148] = 2;
        rom[0x14d] = 0x0c;
        for (bank, bytes) in rom.chunks_mut(0x4000).enumerate() {
            bytes[0x1234] = bank as u8;
        }
        let mut b = Machine::load(rom, crate::CGB_ENTRY).unwrap().bus;
        for bank in 0..8 {
            b.write(0x2000, bank);
            b.write(0xff70, bank);
            b.write(0xff4f, bank & 1);
            b.write(0xd010, bank + 1);
            b.write(0x8010, bank + 2);
            for start in (0..0xfc00u16).step_by(1024) {
                let bytes = b.peek_slice(start, 1024).unwrap();
                assert!(bytes
                    .iter()
                    .enumerate()
                    .all(|(i, &v)| v == b.peek(start + i as u16)));
            }
        }
        for end in [
            0x4000, 0x8000, 0xa000, 0xc000, 0xd000, 0xe000, 0xf000, 0xfe00,
        ] {
            assert!(b.peek_slice(end - 1, 1).is_some());
            assert!(b.peek_slice(end - 1, 2).is_none());
        }
        assert!(b.peek_slice(0xfc00, 1024).is_none());
        assert!(b.peek_slice(0xff04, 1).is_none());
        assert!(b.peek_slice(0x8000, usize::MAX).is_none());
    }

    #[test]
    fn audio_length_clocks_on_div_falling_edges_in_both_speed_modes() {
        for double in [false, true] {
            for early_reset in [false, true] {
                let mut b = color_bus();
                b.lcd.color.as_mut().unwrap().double = double;
                b.reset_divider();
                b.write(0xff26, 0);
                b.write(0xff26, 0x80);
                b.write(0xff11, 63);
                b.write(0xff12, 0xf0);
                b.write(0xff14, 0xc0);
                let elapsed = if early_reset {
                    4096
                } else {
                    8192 - b.dots_per_cycle()
                };
                while b.cycles < elapsed {
                    b.tick();
                }
                assert_eq!(b.peek(0xff26), 0xf1);
                if early_reset {
                    b.write(0xff04, 0);
                } else {
                    b.tick();
                }
                assert_eq!(b.peek(0xff26), 0xf0);
            }
        }
    }

    #[test]
    fn color_banks_are_independent_and_echo_tracks_the_mapped_page() {
        let mut b = color_bus();
        b.write(0xff40, 0);
        for n in 1..=7 {
            b.write(0xff70, n);
            b.write(0xd123, n + 10);
        }
        for n in 0..=7 {
            b.write(0xff70, n);
            assert_eq!(b.read(0xf123), n.max(1) + 10);
            assert_eq!(b.read(0xff70), 0xf8 | n);
        }
        b.write(0x8000, 42);
        b.write(0xff4f, 1);
        assert_eq!(b.read(0x8000), 0);
        b.write(0x8000, 11);
        b.write(0xff4f, 0);
        assert_eq!(b.read(0x8000), 42);
    }

    #[test]
    fn color_oam_dma_allows_the_opposite_bus_and_halt_skips_hblank_dma() {
        let mut b = color_bus();
        b.write(0xc000, 42);
        b.write(0xff46, 0xc0);
        assert_eq!(b.read(0), 0);
        assert_eq!(b.read(0xc000), 255);
        b.write(0xff46, 0);
        assert_eq!(b.read(0), 255);
        assert_eq!(b.read(0xc000), 42);
        while b.dma.is_some() {
            b.tick();
        }
        while b.lcd.mode() != 2 {
            b.tick();
        }
        b.write(0xff51, 0xc0);
        b.write(0xff55, 0x80);
        while b.lcd.mode() != 0 {
            b.halt_tick();
        }
        assert!(!b.stall());
        assert_eq!(b.peek(0x8000), 0);
        while b.lcd.mode() == 0 {
            b.tick();
        }
        while b.lcd.mode() != 0 {
            b.tick();
        }
        while b.stall() {}
        assert_eq!(b.peek(0x8000), 42);
    }

    #[test]
    fn hblank_pauses_the_remaining_transfers_of_an_instruction() {
        let mut rom = vec![0; 32768];
        rom[0x143] = 0xc0;
        rom[0x14d] = 0x27;
        // LD (c000),A. Opcode fetch ends at dot 252. The DMA must see
        // the original source byte before the final CPU store.
        rom[0x100..0x103].copy_from_slice(&[0xea, 0, 0xc0]);
        for double in [false, true] {
            let mut m = Machine::load(rom.clone(), crate::CGB_ENTRY).unwrap();
            m.bus.lcd.color.as_mut().unwrap().double = double;
            m.bus.write(0xc000, 42);
            m.bus.write(0xff51, 0xc0);
            m.bus.write(0xff55, 0x80);
            let width = m.cycle_width();
            while m.cycles() < 252 - width {
                m.bus.tick();
            }
            let _ = m.advance(0, 32 + width, || false);
            assert_eq!(m.cycles(), 284);
            assert_eq!(m.peek(0x8000), 42);
            assert_eq!(m.peek(0xc000), 42);
            assert_eq!(m.registers().pc, 0x100);
            let _ = m.advance(0, 3 * width, || false);
            assert_eq!(m.peek(0xc000), 0x11);
            assert_eq!(m.registers().pc, 0x103);
        }
    }

    #[test]
    fn hblank_copies_one_block_per_line_and_stops_at_the_video_boundary() {
        for double in [false, true] {
            for (dest, blocks) in [(0x8000, 3), (0x9ff0, 1)] {
                let mut b = color_bus();
                b.lcd.color.as_mut().unwrap().double = double;
                b.write(0xff40, 0);
                for n in 0..48 {
                    b.write(0xc000 + n, n as u8 + 1);
                }
                b.write(0xff51, 0xc0);
                b.write(0xff53, (dest >> 8) as u8);
                b.write(0xff54, dest as u8);
                b.write(0xff40, 0x91);
                b.write(0xff55, 0x82);
                for block in 0..blocks {
                    while b.lcd.mode() == 0 {
                        assert!(!b.stall());
                        b.tick();
                    }
                    assert_eq!(b.peek(0xff55), 2 - block as u8);
                    let base = dest + 16 * block;
                    assert_eq!(b.peek(base), 0);
                    while b.lcd.mode() != 0 {
                        assert!(!b.stall());
                        b.tick();
                    }
                    let start = b.cycles;
                    while b.stall() {}
                    assert_eq!(b.cycles - start, 32);
                    for n in 0..16 {
                        assert_eq!(b.peek(base + n), (16 * block + n + 1) as u8);
                    }
                }
                assert_eq!(b.peek(0xff55), 255);
                for _ in 0..456 {
                    b.tick();
                    assert!(!b.stall());
                }
                if dest == 0x9ff0 {
                    assert_eq!(b.peek(0x8000), 0);
                }
            }
        }
    }

    #[test]
    fn transfer_duration_tracks_dots_and_hblank_can_be_cancelled() {
        for double in [false, true] {
            let mut b = color_bus();
            b.lcd.color.as_mut().unwrap().double = double;
            b.write(0xff40, 0);
            for n in 0..48 {
                b.write(0xc000 + n, n as u8 + 1);
            }
            b.write(0xff51, 0xc0);
            b.write(0xff52, 15);
            b.write(0xff53, 0xe0);
            b.write(0xff54, 15);
            b.write(0xff55, 0);
            let start = b.cycles;
            while b.stall() {}
            assert_eq!(b.cycles - start, 32);
            assert_eq!(b.peek(0x800f), 16);
            assert_eq!(b.peek(0xff55), 255);
            b.write(0xff40, 0x91);
            b.write(0xff55, 0x81);
            assert!(!b.stall());
            while b.lcd.mode() != 0 {
                b.tick();
            }
            let start = b.cycles;
            while b.stall() {}
            assert_eq!(b.cycles - start, 32);
            assert_eq!(b.peek(0x801f), 32);
            assert_eq!(b.peek(0xff55), 0);
            b.write(0xff55, 0);
            assert_eq!(b.peek(0xff55), 128);
            for _ in 0..456 {
                b.tick();
            }
            assert!(!b.stall());
            assert_eq!(b.peek(0x8020), 0);
        }
    }

    #[test]
    fn oam_transfer_allows_hram_and_restart_and_blocks_through_the_last_byte() {
        let mut rom = vec![0; 32768];
        rom[0x14d] = 0xe7;
        let mut bus = Machine::load(rom, DMG_ENTRY).unwrap().bus;
        bus.write(0xc000, 42);
        bus.write(0xd000, 99);
        bus.write(0xd09f, 77);
        bus.write(0xff46, 0xc0);
        bus.write(0xff80, 5);
        assert_eq!(bus.oam[0], 42);
        assert_eq!(bus.read(0xff80), 5);
        bus.write(0xd000, 0);
        bus.write(0xff46, 0xd0);
        for _ in 0..159 {
            bus.tick();
        }
        assert_eq!(bus.oam[0], 99);
        assert_eq!(bus.oam[159], 0);
        assert_eq!(bus.read(0xd000), 0xff);
        assert_eq!(bus.oam[159], 77);
        assert_eq!(bus.read(0xd000), 99);
    }

    #[test]
    fn video_bus_access_depends_on_mode_and_region() {
        let mut rom = vec![0; 32768];
        rom[0x14d] = 0xe7;
        let mut bus = Machine::load(rom, DMG_ENTRY).unwrap().bus;
        for (cycle, mode, vram, oam) in [
            (0, 2, true, false),
            (80, 3, false, false),
            (252, 0, true, true),
            (144 * 456, 1, true, true),
        ] {
            while bus.cycles < cycle {
                bus.tick();
            }
            for (addr, allowed) in [(0x8000, vram), (0xfe00, oam)] {
                let before = bus.peek(addr);
                let byte = 0x10 + mode;
                bus.write(addr, byte);
                assert_eq!(bus.peek(addr), if allowed { byte } else { before });
                assert_eq!(bus.read(addr), if allowed { byte } else { 0xff });
                assert_eq!(bus.lcd.mode(), mode);
            }
        }
    }
}

#[cfg(test)]
mod battery_tests {
    use crate::{LoadError, Machine, SaveRamError, CGB_ENTRY, SAVE_RAM_BYTES};

    fn rom() -> Vec<u8> {
        battery_rom(0xc0, 4)
    }

    fn battery_rom(flag: u8, size: u8) -> Vec<u8> {
        let mut rom = vec![0; 32768 << size];
        rom[0x143] = flag;
        rom[0x147..=0x149].copy_from_slice(&[0x1b, size, 2]);
        rom[0x14d] = rom[0x134..=0x14c]
            .iter()
            .fold(0u8, |sum, &byte| sum.wrapping_sub(byte).wrapping_sub(1));
        let global = rom
            .iter()
            .fold(0u16, |sum, &byte| sum.wrapping_add(u16::from(byte)));
        rom[0x14e..0x150].copy_from_slice(&global.to_be_bytes());
        rom
    }

    #[test]
    fn banked_starters_keep_sram_across_rom_switches() {
        for (flag, profile) in [
            (0, crate::DMG_ENTRY),
            (0x80, crate::DMG_ENTRY),
            (0xc0, CGB_ENTRY),
        ] {
            let mut rom = battery_rom(flag, 1);
            rom[0x8000] = 41;
            let sum = u16::from_be_bytes([rom[0x14e], rom[0x14f]]).wrapping_add(41);
            rom[0x14e..0x150].copy_from_slice(&sum.to_be_bytes());
            let mut machine = Machine::load(rom.clone(), profile).unwrap();
            machine.bus.write(0x1000, 10);
            machine.bus.write(0xa000, 55);
            machine.bus.write(0x2000, 2);
            assert_eq!(machine.peek(0x4000), 41);
            machine.bus.write(0x2000, 1);
            assert_eq!(machine.peek(0x4000), 0);
            assert_eq!(machine.peek(0xa000), 55);
            rom[0x8000] ^= 1;
            assert!(matches!(
                Machine::load(rom, profile),
                Err(LoadError::GlobalChecksum)
            ));
        }
    }
    #[test]
    fn small_dmg_checkpoint_survives_reopening() {
        let mut machine = Machine::load(battery_rom(0, 0), crate::DMG_ENTRY).unwrap();
        machine.bus.write(0x1000, 10);
        machine.bus.write(0xa010, 0xb6);
        assert_eq!(machine.committed_save().unwrap().0, 0);
        machine.bus.write(0x1000, 0);
        let (generation, raw) = machine.committed_save().unwrap();
        assert_eq!(generation, 1);
        let mut fresh = Machine::load(battery_rom(0, 0), crate::DMG_ENTRY).unwrap();
        fresh.import_save_ram(&raw[..]).unwrap();
        assert_eq!(fresh.peek(0xa010), 0xff);
        fresh.bus.write(0x1000, 10);
        assert_eq!(fresh.peek(0xa010), 0xb6);
        let mut damaged = battery_rom(0, 0);
        damaged[30000] = 1;
        assert!(matches!(
            Machine::load(damaged, crate::DMG_ENTRY),
            Err(LoadError::GlobalChecksum)
        ));
    }

    #[test]
    fn battery_profile_maps_one_bank_to_cpu_debugger_and_oam_dma() {
        let mut machine = Machine::load(rom(), CGB_ENTRY).unwrap();
        let mut initial = [0xff; SAVE_RAM_BYTES];
        initial[SAVE_RAM_BYTES - 1] = 0x91;
        assert_eq!(
            machine.import_save_ram(&initial[..1]),
            Err(SaveRamError::InvalidLength)
        );
        machine.import_save_ram(&initial).unwrap();
        let bus = &mut machine.bus;
        bus.write(0xa000, 0x11);
        assert_eq!(bus.read(0xa000), 0xff);
        assert_eq!(bus.peek_slice(0xbfff, 1), Some(&[0xff][..]));
        bus.write(0x0000, 0x1a);
        bus.write(0x4000, 0x0f);
        assert_eq!(bus.read(0xbfff), 0x91);
        bus.write(0x2000, 0x1f);
        assert_eq!(bus.cart.bank, 31);
        bus.write(0xa000, 0x5a);
        assert_eq!(bus.read(0xa000), 0x5a);
        assert_eq!(bus.peek_slice(0xa000, 2), Some(&[0x5a, 0xff][..]));
        assert!(bus.peek_slice(0xbfff, 2).is_none());
        assert_eq!(bus.cart.committed_save().unwrap().0, 0);
        bus.write(0xff46, 0xa0);
        while bus.dma.is_some() {
            bus.tick();
        }
        assert_eq!(bus.peek(0xfe00), 0x5a);
        bus.write(0x0000, 0);
        bus.write(0xff46, 0xa0);
        while bus.dma.is_some() {
            bus.tick();
        }
        assert_eq!(bus.peek(0xfe00), 0xff);
        let (generation, saved) = machine.committed_save().unwrap();
        assert_eq!((generation, saved[0]), (1, 0x5a));
        assert_eq!(
            machine.import_save_ram(&initial),
            Err(SaveRamError::AlreadyStarted)
        );
        machine.reset();
        assert_eq!(machine.bank(), 1);
        assert_eq!(machine.save_ram_enabled(), Some(false));
        assert_eq!(machine.peek(0xa000), 0xff);
        assert_eq!(machine.committed_save().unwrap().0, 1);
        assert_eq!(machine.save_ram().unwrap()[0], 0x5a);
        machine.bus.write(0, 0x0a);
        machine.bus.write(0xa000, 0x33);
        machine.reset();
        assert_eq!(machine.save_ram().unwrap()[0], 0x33);
        assert_eq!(machine.committed_save().unwrap().1[0], 0x5a);
    }

    #[test]
    fn invalid_battery_replacement_preserves_progress() {
        let mut machine = Machine::load(rom(), CGB_ENTRY).unwrap();
        machine.import_save_ram(&[0x55; SAVE_RAM_BYTES]).unwrap();
        for (address, byte, expected) in [
            (0x147, 0x1a, LoadError::UnsupportedMapper(0x1a)),
            (
                0x148,
                2,
                LoadError::InvalidCapacity {
                    code: 2,
                    bytes: crate::MAX_ROM_BYTES,
                },
            ),
            (0x149, 3, LoadError::UnsupportedRam(3)),
            (0x143, 0x80, LoadError::UnsupportedProfile),
            (0x14d, 0, LoadError::HeaderChecksum),
            (0x150, 1, LoadError::GlobalChecksum),
        ] {
            let mut wrong = rom();
            wrong[address] = byte;
            assert_eq!(machine.replace(wrong, CGB_ENTRY), Err(expected));
            assert_eq!(machine.save_ram().unwrap()[0], 0x55);
        }
        assert_eq!(
            machine.replace(rom(), crate::DMG_ENTRY),
            Err(LoadError::CgbOnly)
        );
        machine.replace(rom(), CGB_ENTRY).unwrap();
        assert_eq!(machine.save_ram().unwrap()[0], 0xff);
    }
}
