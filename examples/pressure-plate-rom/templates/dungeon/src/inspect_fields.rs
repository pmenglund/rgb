inspect_fields! {
    |room|
    room_id: u8 = room.scene.room,
    player_x: u8 = room.scene.player.x,
    player_y: u8 = room.scene.player.y,
    has_key: bool = room.key,
    unlocked: bool = room.unlocked,
    won: bool = room.won,
    hits: u8 = room.hits,
    bat_x: u8 = room.bat.x,
    bat_y: u8 = room.bat.y,
    best: u8 = room.best,
    clock: u8 = room.clock,
}
