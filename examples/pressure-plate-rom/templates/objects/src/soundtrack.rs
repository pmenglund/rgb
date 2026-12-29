//! Native Objects audio. Only the 64 Hz timer interrupt is enabled.
// SPDX-License-Identifier: MIT
use super::game::Room;
use core::{
    arch::asm,
    ptr::{addr_of_mut, read_volatile, write_volatile},
};
use rgb_game::audio::{cue, Cue, Output, Player};
use rgb_hal::{FrameIo, GameIo, VideoAddress, VideoWrite};
use rgb_target::Dmg;

pub struct Port(pub Dmg);
impl FrameIo for Port {
    fn joypad(&self) -> u8 {
        self.0.joypad()
    }
    fn supports_video(&self, a: VideoAddress) -> bool {
        self.0.supports_video(a)
    }
    fn end_frame(&mut self, writes: &[VideoWrite]) -> usize {
        if writes.iter().any(|w| !self.supports_video(w.address)) {
            return 0;
        }
        // No interrupt masking or LY polling during the long LCD-off uploads.
        // If the LCD is re-enabled, handle any suffix on the next blank.
        if unsafe { read_volatile(0xff40 as *const u8) } & 128 == 0 {
            self.0.end_frame(&[]);
            let mut pending = writes;
            while let Some((w, rest)) = pending.split_first() {
                let address = w.address.address();
                unsafe { write_volatile(address as *mut u8, w.value) };
                pending = rest;
                if address == 0xff40 {
                    break;
                }
            }
            return writes.len() - pending.len();
        }
        let mut pending = writes;
        unsafe {
            self.0.end_frame(&[]);
            asm!("di", options(nostack));
            while let Some((w, rest)) = pending.split_first() {
                if !(144..152).contains(&read_volatile(0xff44 as *const u8)) {
                    break;
                }
                let address = w.address.address();
                write_volatile(address as *mut u8, w.value);
                pending = rest;
                if address == 0xff40 {
                    break;
                }
            }
            asm!("ei", "nop", options(nostack));
        }
        writes.len() - pending.len()
    }
}
impl GameIo for Port {
    // Explicit SDK pulses from custom Rust remain available. Stock interactions
    // publish events instead, so they cannot double-trigger the pulse channel.
    fn pulse(&mut self, period: u16, envelope: u8) {
        unsafe {
            asm!("di", options(nostack));
            self.0.pulse(period, envelope);
            asm!("ei", "nop", options(nostack));
        }
    }
    fn read_slot(&mut self, second: bool) -> [u8; 10] {
        self.0.read_slot(second)
    }
    fn write_slot(&mut self, second: bool, data: &[u8; 10]) -> bool {
        self.0.write_slot(second, data)
    }
}
struct Registers;
impl Output for Registers {
    fn write(&mut self, address: u16, value: u8) {
        // SAFETY: the private player writes only to owned APU registers.
        unsafe { write_volatile(address as *mut u8, value) }
    }
}

static mut PLAYER: Player = Player::NEW;
static mut AUDIO: &[u8] = &[];
core::arch::global_asm!(
    r#"
.section .text.audio_isr,"ax"
.globl _on_timer
_on_timer:
 push af
 push bc
 push de
 push hl
 call _audio_tick
 pop hl
 pop de
 pop bc
 pop af
 reti
"#
);

#[no_mangle]
unsafe extern "C" fn audio_tick() {
    // The only other access is in the critical section below. Bank 2
    // is immutable and permanently mapped after initialization.
    (*addr_of_mut!(PLAYER)).tick(AUDIO, &mut Registers);
}

/// # Safety
/// Called once from the permanent world mapping. It must remain live forever.
pub unsafe fn start(data: &[u8]) {
    asm!("di", options(nostack));
    AUDIO = core::slice::from_raw_parts(data.as_ptr(), data.len());
    for (a, v) in [
        (0xff26, 0),
        (0xff26, 128),
        (0xff24, 119),
        (0xff25, 255),
        (0xff07, 0),
        (0xff04, 0),
        (0xff06, 192),
        (0xff05, 192),
        (0xff0f, 0),
        (0xffff, 4),
        (0xff07, 4),
    ] {
        write_volatile(a as *mut u8, v);
    }
    asm!("ei", "nop", options(nostack));
}
pub fn dispatch(data: &[u8], room: &mut Room, source: Option<u8>, restore: bool, _update: u16) {
    let reset = source.is_none() || room.audio_event == 1;
    let from = source.unwrap_or(room.id);
    let event = if reset {
        Cue::default()
    } else {
        cue(data, from, room.audio_event)
    };
    let enter = (reset || from != room.id).then(|| {
        let mut c = cue(data, room.id, 0);
        if restore {
            c.effect = 0
        }
        c
    });
    let leave = if !reset && from != room.id {
        cue(data, from, 1).effect
    } else {
        0
    };
    // No waiting, allocation, bank switching or nested access under DI.
    unsafe {
        asm!("di", options(nostack));
        let p = &mut *addr_of_mut!(PLAYER);
        if reset {
            *p = Player::NEW;
            for a in [0xff12, 0xff17, 0xff1a, 0xff21] {
                Registers.write(a, 0)
            }
        }
        let _selected = p.dispatch(data, event, enter, leave, &mut Registers);
        #[cfg(rgb_inspect)]
        {
            room.heard = [
                from as u16,
                room.audio_event as u16,
                _selected,
                p.track,
                p.ticks,
                _update,
                u16::from(event.effect != 0)
                    | (u16::from(enter.is_some_and(|e| e.effect != 0)) << 1)
                    | (u16::from(leave != 0) << 2),
            ];
        }
        asm!("ei", "nop", options(nostack));
    }
}
