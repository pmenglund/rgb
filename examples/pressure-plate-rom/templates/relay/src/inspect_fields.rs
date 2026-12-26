inspect_fields! {
    |room|
    room_id: u8 = room.save_id(),
    column: u8 = room.player.0,
    row: u8 = room.player.1,
    power: u8 = room.power,
    dialogue: u8 = room.page,
    hits: u8 = room.hits,
    won: bool = room.won,
}
