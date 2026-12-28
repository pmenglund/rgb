inspect_fields! {
    |room|
    player_x: u16 = room.player.x,
    player_y: u16 = room.player.y,
    camera_x: u16 = room.camera.origin().x,
    camera_y: u16 = room.camera.origin().y,
}
