//! Adapt the compiler's ten-byte slots to authored rules. No ROM references
//! leave the mapped world and no effect is applied until the branch fits.
use super::*;
use rgb_game::rules::{Change, Destination, Event, Flags, Page};

#[path = "rules.rs"]
mod rules;

#[derive(Clone, Copy)]
enum Role {
    Keeper(Flags),
    Door(Destination),
    Pickup(Flags),
    Switch(Flags),
    Beacon,
}

#[derive(Clone, Copy)]
struct Actor {
    role: Role,
    required: Flags,
    forbidden: Flags,
    success: Page,
    locked: Page,
}

/// Stable Studio ID, never an index into the loaded world.
#[derive(Clone, Copy, PartialEq, Eq)]
struct RoomId(u8);

impl Actor {
    fn read(slot: &[u8; 10]) -> Option<Self> {
        let role = match slot[0] {
            NPC => Role::Keeper(Flags(slot[5])),
            DOOR => Role::Door(Destination(slot[6])),
            SWITCH => Role::Switch(Flags(slot[5])),
            PICKUP => Role::Pickup(Flags(slot[5])),
            BEACON => Role::Beacon,
            _ => return None,
        };
        Some(Self {
            role,
            required: Flags(slot[4]),
            forbidden: Flags(if matches!(slot[0], DOOR | BEACON) {
                slot[5]
            } else {
                0
            }),
            success: Page(slot[7]),
            locked: Page(slot[8]),
        })
    }
}

pub(super) fn powered(obj: &[u8; 10], power: u8) -> bool {
    Actor::read(obj).is_some_and(|actor| rules::requirement(actor).allows(Flags(power)))
}

impl Room<'_> {
    pub(super) fn interact(&mut self, obj: &[u8; 10], screen: &mut Screen<impl FrameIo + GameIo>) {
        let Some(actor) = Actor::read(obj) else {
            return;
        };
        let before = Flags(self.power);
        let rule = rules::interaction(actor, RoomId(self.save_id()), before);
        let Some(result) = rule.decide(Event::Interact, before) else {
            return;
        };
        let rooms = self.world.data[0];
        let pages = (self.world.data.len() - HEADER - rooms as usize * STRIDE) / 33;
        if !result.fits(rooms, pages as u8) {
            return;
        }
        match result.change {
            Change::Enter(dest) => self.enter(dest.0),
            Change::Finish => self.won = true,
            other => self.power = other.flags_after(before).0,
        }
        if result.page.0 != 0 {
            self.page = result.page.0;
            self.reload = true;
        }
        if let Some(sound) = result.sound {
            screen.play(sound);
        }
        self.dirty = true;
    }
}
