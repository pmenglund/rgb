//! Shared lifecycle for the single active game on an RGB Arcade cartridge.
#![no_std]

#[cfg_attr(not(arcade_inspect), allow(dead_code))]
mod fields;
#[cfg_attr(not(any(arcade_save, test)), allow(dead_code))]
pub mod saves;
#[cfg(not(arcade_inspect))]
use rgb_inspect as _;
use saves::{Progress, Status};

pub use fields::{Lantern, Plate, Raven};

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum GameId {
    Raven = 1,
    Plate = 2,
    Lantern = 3,
}

pub enum Exit {
    Menu,
}

/// Consume the exact chord until neutral, including the short-hold cancel path.
#[derive(Default)]
pub struct Shortcut {
    held: u8,
}

impl Shortcut {
    pub fn input(&mut self, pad: u8) -> Option<u8> {
        if pad == 0xc0 {
            if self.held < 30 {
                self.held += 1;
            }
        } else if self.held != 0 {
            if pad == 0 {
                let exit = self.held == 30;
                self.held = 0;
                if exit {
                    return None;
                }
            } else if self.held != 30 || !matches!(pad, 64 | 128) {
                // Once armed, the two physical switches may open in
                // different samples. Any third button still cancels.
                self.held = 255;
            }
        } else {
            return Some(pad);
        }
        Some(0)
    }
}

pub struct Arcade {
    pub shortcut: Shortcut,
    #[cfg(arcade_save)]
    save: saves::Save,
    #[cfg(arcade_inspect)]
    update: u16,
    #[cfg(arcade_inspect)]
    row: u8,
    #[cfg(arcade_inspect)]
    id: GameId,
}

#[cfg(arcade_inspect)]
#[no_mangle]
static mut RGB_INSPECT_V2: [u8; 1 + fields::SIZE * 2] = [0; 1 + fields::SIZE * 2];

pub struct Pending {
    #[cfg(arcade_inspect)]
    publication: rgb_inspect::Pending,
}

impl Pending {
    #[inline(always)]
    pub fn commit(self) {
        #[cfg(arcade_inspect)]
        self.publication.commit();
    }
}

impl Arcade {
    /// # Safety
    /// Only the launcher may create this handle. Each game borrows it
    /// exclusively and finishes all pending writes before returning.
    pub unsafe fn new() -> Self {
        Self {
            shortcut: Shortcut::default(),
            #[cfg(arcade_save)]
            save: saves::Save::blank(GameId::Raven),
            #[cfg(arcade_inspect)]
            update: 0,
            #[cfg(arcade_inspect)]
            row: 0,
            #[cfg(arcade_inspect)]
            id: GameId::Raven,
        }
    }

    #[inline(always)]
    pub fn load(&mut self, _game: GameId) -> Status {
        #[cfg(arcade_save)]
        {
            self.save = saves::Save::load(_game);
            self.save.status
        }
        #[cfg(not(arcade_save))]
        Status::Blank
    }

    #[inline(always)]
    pub fn write_failed(&self) -> bool {
        #[cfg(arcade_save)]
        return self.save.status == Status::WriteFailed;
        #[cfg(not(arcade_save))]
        false
    }

    #[inline(always)]
    pub fn progress(&self) -> Progress {
        #[cfg(arcade_save)]
        {
            self.save.progress
        }
        #[cfg(not(arcade_save))]
        Progress::Fresh
    }

    #[inline(always)]
    pub fn store(&mut self, _progress: Progress) -> Status {
        #[cfg(arcade_save)]
        {
            self.save.store(_progress);
            self.save.status
        }
        #[cfg(not(arcade_save))]
        Status::Blank
    }

    #[inline(always)]
    pub fn menu(&mut self, _index: u8, _selected: GameId, phase: u8) -> Pending {
        #[cfg(arcade_inspect)]
        {
            self.row = _index;
            self.id = _selected;
        }
        self.prepare(phase, |_| {})
    }

    #[inline(always)]
    pub fn plate(&mut self, state: Plate) -> Pending {
        self.prepare(1, |bytes| state.write(bytes))
    }

    #[inline(always)]
    pub fn lantern(&mut self, state: Lantern) -> Pending {
        self.prepare(1, |bytes| state.write(bytes))
    }

    #[inline(always)]
    pub fn raven(&mut self, state: Raven) -> Pending {
        self.prepare(1, |bytes| state.write(bytes))
    }

    #[inline(always)]
    fn prepare(&mut self, _phase: u8, _fill: impl FnOnce(&mut [u8; fields::SIZE])) -> Pending {
        #[cfg(arcade_inspect)]
        {
            let mut bytes = [0; fields::SIZE];
            [bytes[0], bytes[1]] = self.update.to_le_bytes();
            self.update = self.update.wrapping_add(1);
            fields::Arcade {
                selected_index: self.row,
                selected_game: self.id as u8,
                active_game: if _phase == 1 { self.id as u8 } else { 0 },
                phase: _phase,
            }
            .write(&mut bytes);
            _fill(&mut bytes);
            // Writes and their final selector must be observed in one LCD
            // interval. Wait for the prior VBlank to end before staging.
            unsafe {
                // LY reads zero during most of line 153. STAT still reports VBlank.
                while (0xff41 as *const u8).read_volatile() & 3 == 1 {}
                let base = core::ptr::addr_of_mut!(RGB_INSPECT_V2).cast::<u8>();
                Pending {
                    publication: rgb_inspect::prepare(base, bytes),
                }
            }
        }
        #[cfg(not(arcade_inspect))]
        Pending {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_hold_needs_release_and_does_not_repeat() {
        for n in [1, 29, 30, 31, 500] {
            let mut shortcut = Shortcut::default();
            assert_eq!(shortcut.input(128), Some(128));
            for _ in 0..n {
                assert_eq!(shortcut.input(192), Some(0));
            }
            assert_eq!(shortcut.input(0), if n < 30 { Some(0) } else { None });
            assert_eq!(shortcut.input(0), Some(0));
        }
    }

    #[test]
    fn release_can_span_samples_in_either_order() {
        for remaining in [64, 128] {
            let mut s = Shortcut::default();
            for _ in 0..30 {
                assert_eq!(s.input(192), Some(0));
            }
            for _ in 0..5 {
                assert_eq!(s.input(remaining), Some(0));
            }
            assert_eq!(s.input(0), None);
        }
    }

    #[test]
    fn mixed_buttons_cancel_until_neutral() {
        let mut s = Shortcut::default();
        for _ in 0..30 {
            s.input(192);
        }
        assert_eq!(s.input(193), Some(0));
        assert_eq!(s.input(192), Some(0));
        assert_eq!(s.input(0), Some(0));
        assert_eq!(s.input(16), Some(16));
    }
}
