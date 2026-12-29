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
    audio_source: u8 = room.heard[0] as u8,
    audio_event: u8 = room.heard[1] as u8,
    audio_effect: u16 = room.heard[2],
    audio_track: u16 = room.heard[3],
    audio_tick: u16 = room.heard[4],
    audio_update: u16 = room.heard[5],
    audio_requests: u8 = room.heard[6] as u8,
}

// Copy the observation before waiting for blank. Only the selector needs
// publishing after the video batch, even on updates with two moving sentries.
pub fn stage(bytes: [u8; SLOT_SIZE]) -> u8 {
    let base = addr_of_mut!(RGB_INSPECT_V1).cast::<u8>();
    unsafe {
        let slot = (base.read_volatile() ^ 1) & 1;
        base.add(1 + usize::from(slot) * SLOT_SIZE)
            .cast::<[u8; SLOT_SIZE]>()
            .write_volatile(bytes);
        0xa0 | slot
    }
}

pub fn commit(selector: u8) {
    unsafe {
        addr_of_mut!(RGB_INSPECT_V1)
            .cast::<u8>()
            .write_volatile(selector)
    };
}
