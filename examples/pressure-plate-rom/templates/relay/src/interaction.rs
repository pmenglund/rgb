//! The original relay rules, shared with the map compiler through object records.
use super::*;

pub(super) fn powered(obj: &[u8; 10], power: u8) -> bool {
    power & obj[4] == obj[4] && (!matches!(obj[0], DOOR | BEACON) || power & obj[5] == 0)
}

impl Room<'_> {
    #[inline(always)]
    pub(super) fn interact(&mut self, obj: &[u8; 10], screen: &mut Screen<impl FrameIo + GameIo>) {
        let kind = obj[0];
        let ready = powered(obj, self.power);
        if ready {
            match kind {
                DOOR => self.enter(obj[6]),
                SWITCH => self.power ^= obj[5],
                PICKUP | NPC => self.power |= obj[5],
                BEACON => self.won = true,
                _ => {}
            }
        }
        let branch = u8::from(!ready);
        if obj[7 + branch as usize] != 0 {
            self.page = obj[7 + branch as usize];
            self.reload = true;
        }
        screen.play(Effect {
            period: if ready { 1790 } else { 950 },
            volume: 10,
            decay: 2,
        });
        self.dirty = true;
    }
}
