//! Optional, bounded observation of writes to a fixed WRAM range or audio registers.
use crate::Machine;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Write {
    pub frame: u64,
    pub cycle: u64,
    pub mode: u8,
    pub line: u8,
    pub address: u16,
    pub value: u8,
}

#[derive(Clone, Default, Debug)]
pub struct Writes {
    pub events: Vec<Write>,
    pub overflow: bool,
}

pub(crate) struct Watch {
    pub first: u16,
    pub end: u16,
    pub writes: Writes,
}

impl Machine {
    /// Replace any existing watch with a bounded audio register trace.
    pub fn watch_audio(&mut self) {
        self.bus.watch = Some(Watch {
            first: 0xff10,
            end: 0xff40,
            writes: Writes::default(),
        });
    }
    pub fn watch_wram(&mut self, first: u16, len: u16) -> bool {
        let Some(end) = first.checked_add(len) else {
            return false;
        };
        if first < 0xc000 || end > 0xd000 || len == 0 {
            return false;
        }
        self.bus.watch = Some(Watch {
            first,
            end,
            writes: Writes::default(),
        });
        true
    }
    pub fn take_writes(&mut self) -> Writes {
        self.bus
            .watch
            .as_mut()
            .map(|w| std::mem::take(&mut w.writes))
            .unwrap_or_default()
    }
}
