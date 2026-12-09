use crate::{cartridge::Cartridge, timing::Timer};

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
    hram: [u8; 127],
    lcd: [u8; 12],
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
            hram: [0; 127],
            // Register storage only. RP02 supplies the LCD clock and rendering.
            lcd: [0x91, 0x86, 0, 0, 0, 0, 0xff, 0xfc, 0xff, 0xff, 0, 0],
        }
    }

    pub fn tick(&mut self) {
        self.cycles += 4;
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
            0xff40..=0xff4b => self.lcd[address as usize - 0xff40],
            0xff80..=0xfffe => self.hram[address as usize - 0xff80],
            0xffff => self.interrupt_enable,
            _ => 0xff,
        }
    }

    pub fn read(&mut self, address: u16) -> u8 {
        self.tick();
        #[cfg(test)]
        if let Some(ram) = &self.flat_ram {
            let value = ram[address as usize];
            self.transfers.push((self.cycles, 1, address, value));
            return value;
        }
        self.peek(address)
    }

    pub fn write(&mut self, address: u16, value: u8) {
        self.tick();
        #[cfg(test)]
        if let Some(ram) = &mut self.flat_ram {
            self.transfers.push((self.cycles, 2, address, value));
            ram[address as usize] = value;
            return;
        }
        match address {
            0..=0x7fff => self.cart.write(address, value),
            0x8000..=0x9fff => self.vram[address as usize & 0x1fff] = value,
            0xc000..=0xfdff => self.wram[address as usize & 0x1fff] = value,
            0xfe00..=0xfe9f => self.oam[address as usize - 0xfe00] = value,
            0xff00 => self.joypad(value, self.buttons),
            0xff04..=0xff07 => self.timer.write(address, value),
            0xff0f => self.interrupt_flags = value & 31,
            0xff40..=0xff43 | 0xff45..=0xff4b => self.lcd[address as usize - 0xff40] = value,
            0xff80..=0xfffe => self.hram[address as usize - 0xff80] = value,
            0xffff => self.interrupt_enable = value,
            _ => {}
        }
    }
}
