#![no_std]
#![feature(asm_experimental_arch)]

use core::ptr::{addr_of_mut, write_volatile};
use rgb_hal::{FrameIo, VideoAddress, VideoWrite};
use rgb_target::{Dmg, FixedScript};
use rgb_vm::{Pass, Vm};

include!(concat!(env!("OUT_DIR"), "/positions.rs"));
static TILES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/tiles.bin"));
static CELLS: &[u8; 360] = include_bytes!(concat!(env!("OUT_DIR"), "/cells.bin"));
// FixedScript borrows from the first 16 KiB, even when the collection spans bank 1.
#[cfg_attr(feature = "multicart", link_section = ".text.rrt0")]
#[no_mangle]
static ROOM_SCRIPT: [u8; 12] = *include_bytes!(concat!(env!("OUT_DIR"), "/script.bin"));
#[cfg(room_replay)]
#[no_mangle]
static mut ROOM_STATE: [u8; 8] = [0; 8];
static mut VM: Vm = Vm::new(0, 0);

fn cell(x: u8, y: u8) -> u16 {
    0x9800 + u16::from(y) * 32 + u16::from(x)
}

fn tile(x: u8, y: u8) -> u8 {
    CELLS[usize::from(y) * 20 + usize::from(x)]
}

fn put(address: u16, value: u8) -> VideoWrite {
    VideoWrite {
        address: VideoAddress::new(address).unwrap(),
        value,
    }
}

fn draw_room(port: &mut Dmg, #[cfg(feature = "multicart")] level: u8) {
    port.end_frame(&[put(0xff40, 0)]);
    for (i, value) in TILES.iter().enumerate() {
        port.end_frame(&[put(0x8000 + i as u16, *value)]);
    }
    for y in 0..18 {
        for x in 0..20 {
            let value = if (x, y) == (PLAYER_X, PLAYER_Y) {
                2
            } else if (x, y) == (LANTERN_X, LANTERN_Y) {
                #[cfg(feature = "multicart")]
                {
                    3 + level
                }
                #[cfg(not(feature = "multicart"))]
                {
                    3
                }
            } else {
                tile(x, y)
            };
            port.end_frame(&[put(cell(x, y), value)]);
        }
    }
    port.end_frame(&[
        put(0xff42, 0),
        put(0xff43, 0),
        put(0xff47, 0xe4),
        put(0xff40, 0x91),
    ]);
}

#[cfg(feature = "multicart")]
pub use main as run;

// A wrapper changes the standalone program's pinned machine code.
// Expand the same loop directly in the appropriate entry function.
macro_rules! entry {
    ($arcade:ident, $body:block) => {
        #[cfg(not(feature = "multicart"))]
        #[gb_rt::entry]
        pub fn main() -> ! $body
        #[cfg(feature = "multicart")]
        pub fn main($arcade: &mut rgb_arcade::Arcade) -> rgb_arcade::Exit $body
    };
}

entry!(arcade, {
    // This cartridge owns the LCD and JOYP. The sole VBlank handler is gb-rt's RETI.
    let mut port = unsafe { Dmg::claim() };
    #[cfg(feature = "multicart")]
    unsafe {
        (*addr_of_mut!(VM)).reset(0, 0);
    }
    #[cfg(feature = "multicart")]
    let level = if arcade.progress() == rgb_arcade::saves::Progress::Lit {
        2
    } else {
        0
    };
    draw_room(
        &mut port,
        #[cfg(feature = "multicart")]
        level,
    );
    unsafe {
        write_volatile(0xff0f as *mut u8, 0);
        write_volatile(0xffff as *mut u8, 1);
        core::arch::asm!("ei", options(nostack));
    }
    let mut script = FixedScript::linked(&ROOM_SCRIPT).unwrap();
    let vm = unsafe { &mut *addr_of_mut!(VM) };
    let (mut x, mut y) = (PLAYER_X, PLAYER_Y);
    let mut previous = 0;
    #[cfg(not(feature = "multicart"))]
    let mut light = 0;
    #[cfg(feature = "multicart")]
    let mut light = {
        vm.globals_mut()[0] = level as u16;
        level
    };
    let mut active = false;
    let mut pad = 0;
    #[cfg(room_replay)]
    let mut frame = 0u8;
    loop {
        #[cfg(feature = "multicart")]
        {
            let Some(filtered) = arcade.shortcut.input(pad) else {
                // Only this game enables interrupts. Relinquish the VBlank
                // handler before releasing the LCD to the menu.
                unsafe {
                    core::arch::asm!("di", options(nostack));
                    write_volatile(0xffff as *mut u8, 0);
                    write_volatile(0xff0f as *mut u8, 0);
                }
                return rgb_arcade::Exit::Menu;
            };
            pad = filtered;
        }
        #[cfg(feature = "multicart")]
        if light == 2 && !active {
            arcade.store(rgb_arcade::saves::Progress::Lit);
        }
        #[cfg(feature = "multicart")]
        let capture = arcade.lantern(rgb_arcade::Lantern {
            active: true,
            x,
            y,
            light,
            script_active: active,
        });
        let fresh = pad & !previous;
        previous = pad;
        let (old_x, old_y, old_light) = (x, y, light);
        let next = match fresh & 15 {
            1 => (x + 1, y),
            2 => (x - 1, y),
            4 => (x, y - 1),
            8 => (x, y + 1),
            _ => (x, y),
        };
        let blocked = next != (x, y)
            && (matches!(tile(next.0, next.1), 1 | 7) || next == (LANTERN_X, LANTERN_Y));
        if !blocked {
            (x, y) = next;
        }
        if fresh & 16 != 0
            && light == 0
            && !active
            && x.abs_diff(LANTERN_X) + y.abs_diff(LANTERN_Y) == 1
        {
            vm.start_script(0, script.origin());
            active = true;
        }
        if active {
            loop {
                match vm.run_pass(&mut script, pad, |_, _| {}).unwrap() {
                    Pass::Busy => continue,
                    Pass::Idle => break,
                    Pass::Done => {
                        active = false;
                        break;
                    }
                    Pass::Exception { .. } => panic!(),
                }
            }
            light = vm.globals()[0] as u8;
        }
        let mut writes = [put(0x9800, 0); 3];
        let mut count = 0;
        if (old_x, old_y) != (x, y) {
            writes[0] = put(cell(old_x, old_y), tile(old_x, old_y));
            writes[1] = put(cell(x, y), 2);
            count = 2;
        }
        if light != old_light {
            writes[count] = put(cell(LANTERN_X, LANTERN_Y), 3 + light);
            count += 1;
        }
        if port.end_frame(&writes[..count]) != count {
            panic!();
        }
        #[cfg(feature = "multicart")]
        capture.commit();
        #[cfg(room_replay)]
        unsafe {
            frame = frame.wrapping_add(1);
            write_volatile(
                addr_of_mut!(ROOM_STATE),
                [x, y, blocked as u8, light, active as u8, pad, frame, 0xa7],
            )
        };
        pad = port.joypad();
    }
});

#[cfg(not(feature = "multicart"))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        core::hint::spin_loop();
    }
}
