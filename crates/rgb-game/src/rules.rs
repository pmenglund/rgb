//! Small, allocation-free rules. Decide from one snapshot, then let the game
//! apply the selected change, dialogue and sound in that order.
//!
//! A dialogue page cannot be used as a destination.
//! ```compile_fail,E0308
//! use rgb_game::rules::{enter, Page};
//! let door = enter(Page(2));
//! ```
//! Each branch can request at most one sound.
//! ```compile_fail,E0599
//! use rgb_game::{rules::*, Effect};
//! let tone = Effect { period: 400, volume: 5, decay: 2 };
//! let wrong = say(Page(1)).play(tone).play(tone);
//! ```
use crate::Effect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flags(pub u8);

/// One-based page number. Zero skips dialogue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Page(pub u8);

/// Runtime room index, independent of any ID used in a save.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Destination(pub u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Interact,
    Defeated,
}

#[derive(Clone, Copy)]
pub struct Condition {
    required: u8,
    forbidden: u8,
}

pub const fn all_on(flags: Flags) -> Condition {
    Condition {
        required: flags.0,
        forbidden: 0,
    }
}

pub const fn all_off(flags: Flags) -> Condition {
    Condition {
        required: 0,
        forbidden: flags.0,
    }
}

impl Condition {
    pub const fn and(self, other: Self) -> Self {
        Self {
            required: self.required | other.required,
            forbidden: self.forbidden | other.forbidden,
        }
    }

    pub const fn allows(self, state: Flags) -> bool {
        state.0 & self.required == self.required && state.0 & self.forbidden == 0
    }
}

/// One mutually exclusive state transition per interaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Stay,
    Grant(Flags),
    Toggle(Flags),
    Enter(Destination),
    Finish,
}

pub const fn grant(flags: Flags) -> Change {
    Change::Grant(flags)
}
pub const fn toggle(flags: Flags) -> Change {
    Change::Toggle(flags)
}
pub const fn enter(room: Destination) -> Change {
    Change::Enter(room)
}
pub const fn say(page: Page) -> Response {
    Change::Stay.say(page)
}

impl Change {
    pub const fn say(self, page: Page) -> Response {
        Response { change: self, page }
    }

    pub const fn flags_after(self, before: Flags) -> Flags {
        match self {
            Self::Grant(flags) => Flags(before.0 | flags.0),
            Self::Toggle(flags) => Flags(before.0 ^ flags.0),
            _ => before,
        }
    }
}

pub struct Response {
    change: Change,
    page: Page,
}

impl Response {
    pub const fn play(self, sound: Effect) -> Outcome {
        Outcome {
            change: self.change,
            page: self.page,
            sound: Some(sound),
        }
    }

    pub const fn silent(self) -> Outcome {
        Outcome {
            change: self.change,
            page: self.page,
            sound: None,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Outcome {
    pub change: Change,
    pub page: Page,
    pub sound: Option<Effect>,
}

impl Outcome {
    /// Reject the whole branch before any effect when a reference is stale.
    pub const fn fits(self, rooms: u8, pages: u8) -> bool {
        self.page.0 <= pages
            && match self.change {
                Change::Enter(room) => room.0 < rooms,
                _ => true,
            }
    }
}

pub struct Trigger(Event);
pub struct Guard(Event, Condition);
pub struct Success(Event, Condition, Outcome);

pub const fn on(event: Event) -> Trigger {
    Trigger(event)
}

impl Trigger {
    pub const fn when(self, condition: Condition) -> Guard {
        Guard(self.0, condition)
    }
}

impl Guard {
    pub const fn then(self, outcome: Outcome) -> Success {
        Success(self.0, self.1, outcome)
    }
}

impl Success {
    pub const fn otherwise(self, denied: Outcome) -> Rule {
        Rule {
            event: self.0,
            condition: self.1,
            success: self.2,
            denied,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Rule {
    event: Event,
    condition: Condition,
    success: Outcome,
    denied: Outcome,
}

impl Rule {
    /// Check authored conditions independently of the current event or state.
    pub const fn is_valid(&self) -> bool {
        self.condition.required & self.condition.forbidden == 0
    }

    /// An unrelated event or contradictory condition triggers neither branch.
    pub fn decide(self, event: Event, state: Flags) -> Option<Outcome> {
        let gate = self.condition;
        if event != self.event || !self.is_valid() {
            None
        } else if gate.allows(state) {
            Some(self.success)
        } else {
            Some(self.denied)
        }
    }
}
