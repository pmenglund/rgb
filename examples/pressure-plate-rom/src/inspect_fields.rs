// Values are sampled from the room for the completed display frame.
inspect_fields! {
    |room|
    player_x: u8 = room.player.0,
    player_y: u8 = room.player.1,
    door_open: bool = room.door_open,
}
