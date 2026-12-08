//! Deterministic host adapter for game and VM tests.
use rgb_hal::{Cartridge, FrameIo, RomAddress, VideoWrite};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Event {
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
    joypad: u8,
    frame: u32,
    lcd_control: u8,
    master_volume: u8,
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
            joypad: *joypad,
            frame: 0,
            lcd_control: 0x91,
            master_volume: 0,
            vblank_capacity: usize::MAX,
            events: Vec::new(),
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
        Some(self.frame as u16)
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
        self.frame = self.frame.wrapping_add(1);
        self.events.push(Event::FrameStart {
            index: self.frame,
            joypad: self.joypad,
        });
        applied
    }
}
