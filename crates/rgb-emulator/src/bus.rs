use crate::{cartridge::Cartridge, lcd::Lcd, timing::Timer};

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
    vram: Box<[u8; 8192]>,
    wram: Box<[u8; 8192]>,
    oam: [u8; 160],
    dma: Option<u16>,
    hram: [u8; 127],
    pub lcd: Lcd,
    pub watch: Option<crate::watch::Watch>,
    transfers_in_flight: Transfers,
}

impl Bus {
    pub fn new(cart: Cartridge) -> Self {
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
            vram: Box::new([0; 8192]),
            wram: Box::new([0; 8192]),
            oam: [0; 160],
            dma: None,
            hram: [0; 127],
            lcd: Lcd::new(),
            watch: None,
            transfers_in_flight: Transfers::default(),
        }
    }

    pub fn begin_instruction(&mut self, budget: u64) {
        let t = &mut self.transfers_in_flight;
        t.limit = t.previous + (budget / 4) as usize;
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

    fn clock(&mut self) {
        self.cycles += 4;
        if let Some(src) = self.dma {
            let offset = src as u8 as usize;
            self.oam[offset] = self.peek(src);
            self.dma = (offset < 159).then_some(src + 1);
        }
        self.interrupt_flags |= self.lcd.tick(&self.vram, &self.oam);
        if self.timer.tick() {
            self.interrupt_flags |= 4;
        }
    }

    pub fn reset_divider(&mut self) {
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

    pub fn peek(&self, address: u16) -> u8 {
        #[cfg(test)]
        if let Some(ram) = &self.flat_ram {
            return ram[address as usize];
        }
        match address {
            0..=0x7fff => self.cart.read(address),
            0x8000..=0x9fff => self.vram[address as usize & 0x1fff],
            0xc000..=0xfdff => self.wram[address as usize & 0x1fff],
            0xfe00..=0xfe9f => self.oam[address as usize - 0xfe00],
            0xff00 => self.joyp(),
            0xff04..=0xff07 => self.timer.read(address),
            0xff0f => self.interrupt_flags | 0xe0,
            0xff40..=0xff4b => self.lcd.read(address),
            0xff80..=0xfffe => self.hram[address as usize - 0xff80],
            0xffff => self.interrupt_enable,
            _ => 0xff,
        }
    }

    pub fn read(&mut self, address: u16) -> u8 {
        let t = &mut self.transfers_in_flight;
        if !t.live() {
            return t.reads[t.cursor - 1];
        }
        let dma_active = self.dma.is_some();
        self.clock();
        #[cfg(test)]
        if let Some(ram) = &self.flat_ram {
            let value = ram[address as usize];
            self.transfers.push((self.cycles, 1, address, value));
            return value;
        }
        let value = if self.blocked(address, dma_active) {
            0xff
        } else {
            self.peek(address)
        };
        let t = &mut self.transfers_in_flight;
        if t.limit != 0 {
            t.reads[t.cursor - 1] = value;
        }
        value
    }

    fn blocked(&self, address: u16, dma_active: bool) -> bool {
        if dma_active && !(0xff80..=0xfffe).contains(&address) && address != 0xff46 {
            return true;
        }
        match address {
            0x8000..=0x9fff => self.lcd.mode() == 3,
            0xfe00..=0xfe9f => self.lcd.mode() >= 2,
            _ => false,
        }
    }

    pub fn write(&mut self, address: u16, value: u8) {
        if !self.transfers_in_flight.live() {
            return;
        }
        let dma_active = self.dma.is_some();
        self.clock();
        #[cfg(test)]
        if let Some(ram) = &mut self.flat_ram {
            self.transfers.push((self.cycles, 2, address, value));
            ram[address as usize] = value;
            return;
        }
        if self.blocked(address, dma_active) {
            return;
        }
        match address {
            0..=0x7fff => self.cart.write(address, value),
            0x8000..=0x9fff => self.vram[address as usize & 0x1fff] = value,
            0xc000..=0xfdff => {
                self.wram[address as usize & 0x1fff] = value;
                if let Some(watch) = &mut self.watch {
                    let address = 0xc000 | (address & 0x1fff);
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
            0xfe00..=0xfe9f => self.oam[address as usize - 0xfe00] = value,
            0xff00 => self.joypad(value, self.buttons),
            0xff04..=0xff07 => self.timer.write(address, value),
            0xff0f => self.interrupt_flags = value & 31,
            0xff46 => {
                self.lcd.write(address, value);
                let page = if value >= 0xe0 { value - 0x20 } else { value };
                self.dma = Some(u16::from(page) << 8);
            }
            0xff40..=0xff4b => self.interrupt_flags |= self.lcd.write(address, value),
            0xff80..=0xfffe => self.hram[address as usize - 0xff80] = value,
            0xffff => self.interrupt_enable = value,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Machine, DMG_ENTRY};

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
