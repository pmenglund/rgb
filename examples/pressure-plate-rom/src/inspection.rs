//! Development build only. Publish a complete update, then select it with one byte.
use crate::game::Cell;
use core::ptr::addr_of_mut;

// Host layout: selector, then two slots of [update_lo, update_hi, x, y, door_open].
#[no_mangle]
static mut RGB_INSPECT_V1: [u8; 11] = [0; 11];

pub fn publish(update: u16, player: Cell, door_open: bool) {
    let slot = (update & 1) as u8;
    let [lo, hi] = update.to_le_bytes();
    let fields = [lo, hi, player.0, player.1, u8::from(door_open)];
    let base = addr_of_mut!(RGB_INSPECT_V1).cast::<u8>();
    // The game loop is the sole writer. The previous slot stays readable until commit.
    unsafe {
        base.add(1 + usize::from(slot) * fields.len())
            .cast::<[u8; 5]>()
            .write_volatile(fields);
        base.write_volatile(0xa0 | slot);
    }
}
