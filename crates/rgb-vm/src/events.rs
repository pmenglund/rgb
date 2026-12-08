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
        }
    };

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
