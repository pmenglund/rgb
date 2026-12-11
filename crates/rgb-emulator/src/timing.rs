//! The bus transfers one byte per machine cycle (four DMG T-cycles).
pub(crate) struct Timer {
    divider: u16,
    counter: u8,
    modulo: u8,
    control: u8,
    input_mask: u16,
    pending: bool,
    reloaded: bool,
}

impl Timer {
    pub fn new() -> Self {
        Self {
            divider: 0xab00,
            counter: 0,
            modulo: 0,
            control: 0,
            input_mask: 0,
            pending: false,
            reloaded: false,
        }
    }

    fn input(&self) -> bool {
        self.divider & self.input_mask != 0
    }

    fn falling_edge(&mut self, old: bool) {
        if old && !self.input() {
            (self.counter, self.pending) = self.counter.overflowing_add(1);
        }
    }

    /// A pending overflow reloads one machine cycle later, requesting IF bit 2.
    #[inline]
    pub fn tick(&mut self) -> bool {
        if self.input_mask == 0 && !self.pending {
            self.reloaded = false;
            self.divider = self.divider.wrapping_add(4);
            return false;
        }
        self.reloaded = self.pending;
        if self.pending {
            self.pending = false;
            self.counter = self.modulo;
        }
        let old = self.input();
        self.divider = self.divider.wrapping_add(4);
        self.falling_edge(old);
        self.reloaded
    }

    pub fn read(&self, address: u16) -> u8 {
        match address {
            0xff04 => (self.divider >> 8) as u8,
            0xff05 => self.counter,
            0xff06 => self.modulo,
            0xff07 => self.control | 0xf8,
            _ => unreachable!(),
        }
    }

    pub fn write(&mut self, address: u16, value: u8) {
        let old = self.input();
        match address {
            0xff04 => self.divider = 0,
            0xff05 if self.reloaded => return,
            0xff05 => {
                self.counter = value;
                self.pending = false;
            }
            0xff06 => {
                self.modulo = value;
                if self.reloaded {
                    self.counter = value;
                }
            }
            0xff07 => {
                self.control = value & 7;
                self.input_mask =
                    [0, 0, 0, 0, 1 << 9, 1 << 3, 1 << 5, 1 << 7][self.control as usize];
            }
            _ => unreachable!(),
        }
        self.falling_edge(old);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frequencies_and_divider_wrap() {
        for (mode, period) in [(0, 1024), (1, 16), (2, 64), (3, 256)] {
            let mut t = Timer::new();
            t.write(0xff04, 0);
            t.write(0xff07, mode | 4);
            for _ in 1..period / 4 {
                t.tick();
            }
            assert_eq!(t.read(0xff05), 0);
            t.tick();
            assert_eq!(t.read(0xff05), 1);
        }
        let mut t = Timer::new();
        t.divider = 0xfffc;
        t.tick();
        assert_eq!(t.read(0xff04), 0);
    }

    #[test]
    fn divider_reset_and_control_changes_count_only_falling_edges() {
        for (address, value) in [(0xff04, 0xff), (0xff07, 0), (0xff07, 6)] {
            let mut t = Timer::new();
            t.write(0xff07, 5);
            t.tick();
            t.tick();
            t.write(address, value);
            assert_eq!(t.read(0xff05), 1);
            t.write(address, value);
            assert_eq!(t.read(0xff05), 1);
        }
    }

    fn overflow() -> Timer {
        let mut t = Timer::new();
        t.write(0xff06, 0x42);
        t.write(0xff05, 0xff);
        t.write(0xff07, 5);
        for _ in 0..4 {
            assert!(!t.tick());
        }
        assert_eq!(t.read(0xff05), 0);
        t
    }

    #[test]
    fn disabling_timer_preserves_reload_and_advances_divider() {
        let mut t = overflow();
        t.write(0xff07, 0);
        assert!(t.tick());
        t.write(0xff05, 0x55);
        assert_eq!(t.read(0xff05), 0x42);
        assert!(!t.tick());
        t.write(0xff05, 0x55);
        for _ in 0..64 {
            assert!(!t.tick());
        }
        assert_eq!(t.read(0xff05), 0x55);
        assert_eq!(t.read(0xff04), 0xac);
    }

    #[test]
    fn overflow_delays_interrupt_and_handles_write_collisions() {
        let mut t = overflow();
        t.write(0xff05, 0x33);
        assert!(!t.tick());
        assert_eq!(t.read(0xff05), 0x33);
        let mut t = overflow();
        assert!(t.tick());
        assert_eq!(t.read(0xff05), 0x42);
        t.write(0xff05, 0x55);
        assert_eq!(t.read(0xff05), 0x42);
        t.write(0xff06, 0x66);
        assert_eq!(t.read(0xff05), 0x66);
        assert!(!t.tick());
    }
}
