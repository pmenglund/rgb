//! Behavior for this game. Edit placement, requirements and text in Studio.
use super::{Actor, Role, RoomId};
use rgb_game::rules::{Event::Interact, *};
use rgb_game::Effect;

const CONFIRM: Effect = Effect {
    period: 1790,
    volume: 10,
    decay: 2,
};
const DENIED: Effect = Effect {
    period: 950,
    ..CONFIRM
};

pub(super) fn requirement(actor: Actor) -> Condition {
    all_on(actor.required).and(all_off(actor.forbidden))
}

pub(super) fn interaction(actor: Actor, _room: RoomId, _before: Flags) -> Rule {
    let change = match actor.role {
        Role::Keeper(reward) => grant(reward),
        Role::Door(destination) => enter(destination),
        Role::Switch(lamps) => toggle(lamps),
        Role::Pickup(item) => grant(item),
        Role::Beacon => Change::Finish,
    };
    on(Interact)
        .when(requirement(actor))
        .then(change.say(actor.success).play(CONFIRM))
        .otherwise(say(actor.locked).play(DENIED))
}
