inspect_fields! {
    |room|
    room: u8 = room.id,
    x: u8 = room.player.0,
    y: u8 = room.player.1,
    clock: u8 = room.clock,
    animation: u8 = room.frame(),
    trigger: bool = room.trigger,
}
