inspect_fields! {
    |room|
    room_id: u8 = room.save_id(),
    column: u8 = room.player.0,
    row: u8 = room.player.1,
    power: u8 = room.power,
    dialogue: u8 = room.page,
    hits: u8 = room.hits,
    won: bool = room.won,
    room_lifetime: u16 = room.lifetime,
    clock: u8 = room.clock(),
    sentry_x: u8 = room.sentry(0).0,
    sentry_y: u8 = room.sentry(0).1,
    second_x: u8 = room.sentry(1).0,
    second_y: u8 = room.sentry(1).1,
}
