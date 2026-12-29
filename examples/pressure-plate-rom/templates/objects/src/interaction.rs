//! Adapt the compiler's ten-byte slots to authored rules. No ROM references
//! leave the mapped world and no effect is applied until the branch fits.
use super::*;
use rgb_game::rules::{on, Change, Destination, Event, Flags, Page};

#[path = "rules.rs"]
mod rules;

#[derive(Clone, Copy)]
enum Role {
    Keeper(Flags),
    Door(Destination, RoomId),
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
    fn read(world: &World, slot: &[u8; 10]) -> Option<Self> {
        let role = match slot[0] {
            NPC => Role::Keeper(Flags(slot[5])),
            DOOR if slot[6] < world.data[0] => {
                // Keep the runtime index for entry and the permanent ID for authored rules.
                Role::Door(Destination(slot[6]), RoomId(world.room(slot[6])[11]))
            }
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

impl Room<'_> {
    pub(super) fn powered(&self, obj: &[u8; 10]) -> bool {
        Actor::read(self.world, obj).is_some_and(|actor| {
            rules::requirement(actor, RoomId(self.save_id())).allows(Flags(self.power))
        })
    }

    pub(super) fn interact(&mut self, obj: &[u8; 10]) {
        let Some(actor) = Actor::read(self.world, obj) else {
            return;
        };
        let before = Flags(self.power);
        let room = RoomId(self.save_id());
        let gate = on(Event::Interact).when(rules::requirement(actor, room));
        let rule = rules::interaction(actor, room, before, gate);
        let Some(result) = rule.decide(Event::Interact, before) else {
            return;
        };
        let rooms = self.world.data[0];
        let pages = (self.world.data.len() - HEADER - rooms as usize * STRIDE) / 33;
        if !result.fits(rooms, pages as u8) {
            return;
        }
        self.audio_event = if rules::requirement(actor, room).allows(before) {
            2
        } else {
            3
        };
        match result.change {
            Change::Enter(dest) => self.enter(dest.0),
            Change::Finish => self.won = true,
            other => self.power = other.flags_after(before).0,
        }
        if result.page.0 != 0 {
            self.page = result.page.0;
            self.reload = true;
        }
        // The published branch owns audio. The starter's Confirm and Denied
        // defaults live in audio.json and are played once by the dispatcher.
        self.dirty = true;
    }
}
