inspect_fields! {
    |room|
    defeated: u8 = room.defeated,
    open: bool = room.unlocked,
    sounds: u8 = room.sounds,
    speed_a: u8 = room.speed(0),
    speed_b: u8 = room.speed(1),
    speed_c: u8 = room.speed(2),
    speed_d: u8 = room.speed(3),
}
