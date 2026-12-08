//! Input bindings, timer state and music callbacks in GBVM slot order.
use super::{Cartridge, Error, Stream, Vm};

#[derive(Clone, Copy, Default)]
#[repr(C, packed)]
pub struct ScriptEvent {
    pub handle: u16,
    pub bank: u8,
    pub address: u16,
}

#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct Timer {
    pub interval: u8,
    pub remaining: u8,
}

#[repr(C)]
pub struct Events {
    pub inputs: [ScriptEvent; 8],
    pub input_slots: [u8; 8],
    pub timers: [ScriptEvent; 4],
    pub timer_values: [Timer; 4],
    pub music: [ScriptEvent; 4],
    queue: [u8; 4],
    head: u8,
    tail: u8,
}

impl Events {
    pub const EMPTY: Self = {
        let event = ScriptEvent {
            handle: 0,
            bank: 0,
            address: 0,
        };
        Self {
            inputs: [event; 8],
            input_slots: [0; 8],
            timers: [event; 4],
            timer_values: [Timer {
                interval: 0,
                remaining: 0,
            }; 4],
            music: [event; 4],
            queue: [0; 4],
            head: 0,
            tail: 0,
        }
    };

    /// Publish a row event from the music driver. At capacity the oldest
    /// unread routine is replaced, matching the four-slot GBVM ring.
    pub fn queue_music(&mut self, routine: u8) {
        self.head = (self.head + 1) & 3;
        if self.head == self.tail {
            self.tail = (self.tail + 1) & 3;
        }
        self.queue[usize::from(self.head)] = routine;
    }

    pub(super) fn next_music(&mut self) -> Option<u8> {
        if self.tail == self.head {
            return None;
        }
        self.tail = (self.tail + 1) & 3;
        Some(self.queue[usize::from(self.tail)])
    }

    pub fn state_bytes(&self) -> [u8; 96] {
        let mut bytes = [0; 96];
        for (events, dest) in [
            (&self.inputs[..], 0),
            (&self.timers[..], 48),
            (&self.music[..], 76),
        ] {
            for (i, event) in events.iter().enumerate() {
                let off = dest + i * 5;
                bytes[off..off + 2].copy_from_slice(&event.handle.to_le_bytes());
                bytes[off + 2] = event.bank;
                bytes[off + 3..off + 5].copy_from_slice(&event.address.to_le_bytes());
            }
        }
        bytes[40..48].copy_from_slice(&self.input_slots);
        for (i, timer) in self.timer_values.iter().enumerate() {
            bytes[68 + i * 2..70 + i * 2].copy_from_slice(&[timer.interval, timer.remaining]);
        }
        bytes
    }
}

impl Vm {
    pub fn events(&self) -> &Events {
        &self.events
    }

    pub fn events_mut(&mut self) -> &mut Events {
        &mut self.events
    }

    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.engine"
    )]
    pub(super) fn event_step(
        &mut self,
        opcode: u8,
        stream: &mut Stream<'_, impl Cartridge>,
    ) -> Result<(), Error> {
        match opcode {
            0x55 | 0x58 | 0x65 => {
                let address = stream.word()?;
                let bank = stream.byte()?;
                let id = stream.byte()?;
                let event = match opcode {
                    0x55 => &mut self.events.inputs[usize::from(id.wrapping_sub(1) & 7)],
                    0x58 => &mut self.events.timers[usize::from(id.wrapping_sub(1) & 3)],
                    _ => &mut self.events.music[usize::from(id & 3)],
                };
                event.bank = bank;
                event.address = address;
            }
            0x53 | 0x5f => {
                let slot = if opcode == 0x53 { stream.byte()? } else { 0 };
                let mask = stream.byte()?;
                for (i, binding) in self.events.input_slots.iter_mut().enumerate() {
                    if mask & (1 << i) != 0 {
                        *binding = slot;
                    }
                }
            }
            0x59 | 0x72 | 0x73 => {
                let interval = if opcode == 0x59 { stream.byte()? } else { 0 };
                let id = stream.byte()?.wrapping_sub(1) & 3;
                let timer = &mut self.events.timer_values[usize::from(id)];
                match opcode {
                    0x59 => {
                        timer.interval = interval;
                        timer.remaining = interval;
                    }
                    0x72 => timer.interval = 0,
                    _ => timer.remaining = timer.interval,
                }
            }
            _ => return Err(Error::UnsupportedOpcode(opcode)),
        }
        Ok(())
    }
}

impl Vm {
    /// Process an engine input frame. Bindings with bit seven set consume
    /// the button before the game receives the returned sample.
    pub fn update_input_events(&mut self, mut joy: u8, previous: u8) -> u8 {
        for i in 0..8 {
            let bit = 1 << i;
            if joy & bit == 0 {
                continue;
            }
            let binding = self.events.input_slots[i];
            let id = (binding & 15).wrapping_sub(1);
            let Some(event) = self.events.inputs.get(usize::from(id)).copied() else {
                continue;
            };
            if event.address == 0 {
                continue;
            }
            if binding & 128 != 0 {
                joy &= !bit;
            }
            if previous & bit == 0 && (event.handle == 0 || event.handle & 0x8000 != 0) {
                self.spawn_context(
                    event.address,
                    event.bank,
                    super::threads::Handle::Input(id),
                    &[u16::from(bit)],
                );
            }
        }
        joy
    }
    /// Tick the engine timer clock (the game chooses when this clock ticks).
    pub fn update_timers(&mut self) {
        for i in 0..4 {
            let timer = &mut self.events.timer_values[i];
            if timer.interval == 0 {
                continue;
            }
            timer.remaining = timer.remaining.wrapping_sub(1);
            if timer.remaining != 0 {
                continue;
            }
            timer.remaining = timer.interval;
            let e = self.events.timers[i];
            if e.address != 0 && (e.handle == 0 || e.handle & 0x8000 != 0) {
                self.spawn_context(
                    e.address,
                    e.bank,
                    super::threads::Handle::Timer(i as u8),
                    &[],
                );
            }
        }
    }
    pub fn update_music_events(&mut self) {
        while let Some(data) = self.events.next_music() {
            let i = data & 3;
            let e = self.events.music[usize::from(i)];
            if e.address == 0 {
                break;
            }
            if e.handle == 0 || e.handle & 0x8000 != 0 {
                self.spawn_context(
                    e.address,
                    e.bank,
                    super::threads::Handle::Music(i),
                    &[u16::from(data >> 4)],
                );
            }
        }
    }
}
