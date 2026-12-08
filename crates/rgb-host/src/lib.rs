//! Deterministic host adapter for game and VM tests.
use rgb_hal::{Cartridge, FrameIo, RomAddress, VideoWrite};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Event {
    SerialByte(u8),
    SerialStart {
        byte: u8,
        internal: bool,
    },
    SgbPacket([u8; 16]),
    DebugBreak {
        wait_for_vblank: bool,
    },
    RomRead {
        location: RomAddress,
        value: Option<u8>,
    },
    VideoWrite(VideoWrite),
    FrameStart {
        index: u32,
        joypad: u8,
    },
}

pub struct Host<'a> {
    rom: &'a [u8],
    samples: &'a [u8],
    modal_samples: std::collections::VecDeque<u8>,
    modal_held: Option<u8>,
    joypad: u8,
    frame: u32,
    extra_vblanks: u16,
    lcd_control: u8,
    master_volume: u8,
    memory: Box<[u8]>,
    color_palettes: [[u8; 64]; 2],
    color_vram: Option<Box<[u8]>>,
    sram: Box<[u8]>,
    rtc: [u8; 5],
    rtc_latched: [u8; 5],
    rtc_cycles: u32,
    ram_bank: u8,
    vblank_capacity: usize,
    events: Vec<Event>,
}

impl<'a> Host<'a> {
    /// Frame zero uses the first sample. An empty replay starts with no
    /// buttons pressed. A finished replay holds its most recent sample.
    pub fn new(rom: &'a [u8], samples: &'a [u8]) -> Self {
        let (joypad, remaining) = samples.split_first().unwrap_or((&0, &[]));
        Self {
            rom,
            samples: remaining,
            modal_samples: Default::default(),
            modal_held: None,
            joypad: *joypad,
            frame: 0,
            extra_vblanks: 0,
            lcd_control: 0x91,
            master_volume: 0,
            sram: vec![0; 4 * 8192].into_boxed_slice(),
            color_palettes: [[0; 64]; 2],
            color_vram: None,
            memory: vec![0; 0x8000].into_boxed_slice(),
            rtc: [0; 5],
            rtc_latched: [0; 5],
            rtc_cycles: 0,
            ram_bank: 0,
            vblank_capacity: usize::MAX,
            events: Vec::new(),
        }
    }

    pub fn set_modal_samples(&mut self, samples: impl IntoIterator<Item = u8>) {
        self.modal_samples = samples.into_iter().collect();
        self.modal_held = None;
    }
    pub fn set_color_hardware(&mut self, color: bool) {
        self.color_vram = color.then(|| vec![0; 8192].into_boxed_slice());
    }
    pub fn color_palettes(&self) -> &[[u8; 64]; 2] {
        &self.color_palettes
    }
    pub fn vram(&self, bank: u8) -> Option<&[u8]> {
        match bank {
            0 => Some(&self.memory[..8192]),
            1 => self.color_vram.as_deref(),
            _ => None,
        }
    }
    /// Bound writes per VBlank for a deterministic short-window test.
    pub fn with_vblank_capacity(mut self, writes: usize) -> Self {
        self.vblank_capacity = writes;
        self
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }
}

impl Cartridge for Host<'_> {
    fn sgb_packet(&mut self, packet: &[u8; 16]) -> bool {
        self.events.push(Event::SgbPacket(*packet));
        true
    }
    fn serial_start(&mut self, byte: u8, internal: bool) -> bool {
        self.memory[0x7f01] = byte;
        self.memory[0x7f02] = 128 | u8::from(internal);
        self.events.push(Event::SerialStart { byte, internal });
        true
    }
    fn serial_exchange(&mut self, byte: u8) -> Option<u8> {
        self.events.push(Event::SerialByte(byte));
        Some(0xff) // An open link cable clocks in ones.
    }
    fn serial_interrupt(&mut self, enabled: bool) -> Option<bool> {
        let ie = &mut self.memory[0x7fff];
        let previous = *ie;
        *ie = (previous & !8) | (u8::from(enabled) << 3);
        Some(previous & 8 != 0)
    }
    fn modal_input(&mut self) -> Option<u8> {
        if let Some(joy) = self.modal_samples.pop_front() {
            self.modal_held = Some(joy);
        }
        Some(self.modal_held.unwrap_or(self.joypad))
    }
    fn wait_vblank(&mut self) -> bool {
        self.extra_vblanks = self.extra_vblanks.wrapping_add(1);
        true
    }
    fn color_hardware(&self) -> bool {
        self.color_vram.is_some()
    }
    fn read_vram(&mut self, bank: u8, address: u16) -> Option<u8> {
        self.vram(bank)?
            .get(usize::from(address.checked_sub(0x8000)?))
            .copied()
    }
    fn write_vram(&mut self, bank: u8, address: u16, value: u8) -> bool {
        if !(0x8000..0xa000).contains(&address) {
            return false;
        }
        let slot = usize::from(address - 0x8000);
        match bank {
            0 => self.memory[slot] = value,
            1 => {
                let Some(bytes) = self.color_vram.as_mut() else {
                    return false;
                };
                bytes[slot] = value;
            }
            _ => return false,
        }
        true
    }
    fn debug_break(&mut self, wait_for_vblank: bool) -> bool {
        self.events.push(Event::DebugBreak { wait_for_vblank });
        self.extra_vblanks = self.extra_vblanks.wrapping_add(u16::from(wait_for_vblank));
        true
    }
    fn read_memory(&mut self, address: u16) -> Option<u8> {
        match address {
            0xa000..=0xbfff => self
                .sram
                .get(usize::from(self.ram_bank & 3) * 8192 + usize::from(address - 0xa000))
                .copied(),
            0xff69 | 0xff6b => {
                let index = self.memory[usize::from(address - 0x8001)] & 63;
                Some(self.color_palettes[usize::from(address == 0xff6b)][usize::from(index)])
            }
            0xff40 => Some(self.lcd_control),
            0xff24 => Some(self.master_volume),
            _ => self
                .memory
                .get(usize::from(address.checked_sub(0x8000)?))
                .copied(),
        }
    }
    fn write_memory(&mut self, address: u16, value: u8) -> bool {
        match address {
            0xa000..=0xbfff => {
                self.sram[usize::from(self.ram_bank & 3) * 8192 + usize::from(address - 0xa000)] =
                    value
            }
            0xff69 | 0xff6b => {
                let index = &mut self.memory[usize::from(address - 0x8001)];
                self.color_palettes[usize::from(address == 0xff6b)][usize::from(*index & 63)] =
                    value;
                if *index & 128 != 0 {
                    *index = 128 | (index.wrapping_add(1) & 63);
                }
            }
            0xff40 => self.lcd_control = value,
            0xff24 => self.master_volume = value,
            0x8000..=0xffff => self.memory[usize::from(address - 0x8000)] = value,
            _ => return false,
        }
        true
    }
    fn select_ram(&mut self, bank: u8) -> bool {
        self.ram_bank = bank;
        true
    }
    fn latch_rtc(&mut self) -> bool {
        self.rtc_latched = self.rtc;
        true
    }
    fn read_ram_port(&self) -> Option<u8> {
        self.rtc_latched
            .get(usize::from((self.ram_bank & 15).checked_sub(8)?))
            .copied()
    }
    fn write_ram_port(&mut self, value: u8) -> bool {
        let mask = match self.ram_bank & 15 {
            8 => {
                self.rtc_cycles = 0;
                63
            }
            9 => 63,
            10 => 31,
            11 => 255,
            12 => 0xc1,
            _ => return false,
        };
        self.rtc[usize::from((self.ram_bank & 15) - 8)] = value & mask;
        true
    }
    fn read_register(&self, register: rgb_hal::Register) -> Option<u8> {
        Some(match register {
            rgb_hal::Register::LcdControl => self.lcd_control,
            rgb_hal::Register::MasterVolume => self.master_volume,
        })
    }
    fn write_register(&mut self, register: rgb_hal::Register, value: u8) -> bool {
        match register {
            rgb_hal::Register::LcdControl => self.lcd_control = value,
            rgb_hal::Register::MasterVolume => self.master_volume = value,
        }
        true
    }
    fn frame_counter(&self) -> Option<u16> {
        Some((self.frame as u16).wrapping_add(self.extra_vblanks))
    }

    fn read_rom(&mut self, location: RomAddress) -> Option<u8> {
        let offset =
            usize::from(location.mapped_bank()) * 0x4000 + usize::from(location.address() & 0x3fff);
        let value = self.rom.get(offset).copied();
        self.events.push(Event::RomRead { location, value });
        value
    }
}

impl FrameIo for Host<'_> {
    fn joypad(&self) -> u8 {
        self.joypad
    }

    fn end_frame(&mut self, writes: &[VideoWrite]) -> usize {
        let applied = writes.len().min(self.vblank_capacity);
        self.events
            .extend(writes[..applied].iter().copied().map(Event::VideoWrite));
        if let Some((sample, remaining)) = self.samples.split_first() {
            self.joypad = *sample;
            self.samples = remaining;
        }
        if self.rtc[4] & 64 == 0 {
            self.rtc_cycles += 70224;
            if self.rtc_cycles >= 4194304 {
                self.rtc_cycles -= 4194304;
                let mut carry = true;
                for (value, limit) in self.rtc[..4].iter_mut().zip([60, 60, 24, 0]) {
                    *value = value.wrapping_add(1);
                    if *value != limit {
                        carry = false;
                        break;
                    }
                    *value = 0;
                }
                if carry {
                    self.rtc[4] ^= 1;
                    if self.rtc[4] & 1 == 0 {
                        self.rtc[4] |= 128;
                    }
                }
            }
        }
        self.frame = self.frame.wrapping_add(1);
        self.events.push(Event::FrameStart {
            index: self.frame,
            joypad: self.joypad,
        });
        applied
    }
}
