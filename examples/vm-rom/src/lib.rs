#![no_std]

use core::ptr::{addr_of, addr_of_mut, read_volatile, write_volatile};
use rgb_hal::{FrameIo, FrameStatus, VideoAddress, VideoWrite};
use rgb_target::{Dmg, FixedScript};
use rgb_vm::{Pass, Vm, Word};

#[no_mangle]
static STACK_SCRIPT: [u8; 12] = [1, 0x12, 0x34, 0x13, 0xff, 0xff, 0, 7, 2, 1, 0x18, 0];
#[no_mangle]
static INPUT_SCRIPT: [u8; 12] = [0x54, 0, 0, 7, 0x18, 0x54, 0, 0, 7, 0x27, 0, 1];
#[no_mangle]
static mut V02_STATE: u8 = 0;
#[no_mangle]
static mut V02_CASE: u8 = 0;
#[no_mangle]
static mut V02_EVENTS: u8 = 0;
// The emulator reads one record at the publish function entry, then takes
// an independent snapshot of the globals and stack at the reported addresses.
#[no_mangle]
static mut V02_RECORD: [u16; 16] = [0; 16];
static mut STORAGE: Vm = Vm::new(0, 0);

fn wait_for_input() {
    unsafe {
        write_volatile(addr_of_mut!(V02_STATE), 1);
        while read_volatile(addr_of!(V02_STATE)) == 1 {}
    }
}

#[inline(never)]
#[no_mangle]
extern "C" fn v02_publish() {
    unsafe {
        let count = read_volatile(addr_of!(V02_EVENTS));
        if count == 255 {
            finish(3);
        }
        write_volatile(addr_of_mut!(V02_EVENTS), count + 1);
    }
}

fn publish(vm: &Vm, record: &mut [u16; 16]) {
    record[8] = vm.globals().as_ptr() as u16;
    record[9] = vm.stack().as_ptr() as u16;
    record[10] = vm.stack().len() as u16;
    unsafe { write_volatile(addr_of_mut!(V02_RECORD), *record) };
    v02_publish();
}

fn finish(status: u8) -> ! {
    unsafe { write_volatile(addr_of_mut!(V02_STATE), status) };
    loop {
        core::hint::spin_loop();
    }
}

#[no_mangle]
static mut V02_PROBE: [u8; 48] = [0; 48];

fn save_probe(index: usize, value: u8) {
    // Only this cartridge writes the result buffer. The emulator reads it at completion.
    unsafe { write_volatile(addr_of_mut!(V02_PROBE).cast::<u8>().add(index), value) }
}

fn port_probe(mut dmg: Dmg) -> ! {
    for sample in 0..9 {
        if sample != 0 {
            wait_for_input();
            dmg.end_frame(&[]);
        }
        save_probe(sample, dmg.joypad());
    }
    let write = |address, value| VideoWrite {
        address: VideoAddress::new(address).unwrap(),
        value,
    };
    let mut batch = [write(0x9900, 0); 32];
    for (i, item) in batch.iter_mut().enumerate() {
        *item = write(0x9900 + i as u16, i as u8 + 1);
    }
    let mut next = 0;
    let mut pass = 0;
    while next < batch.len() {
        let result = dmg.end_frame_checked(&batch[next..]);
        if result.applied == 0 || pass >= 32 {
            finish(3);
        }
        next += result.applied;
        let expected = if next == batch.len() {
            FrameStatus::Complete
        } else {
            FrameStatus::WindowEnded
        };
        if result.status != expected {
            finish(3);
        }
        save_probe(12 + pass, result.applied as u8);
        pass += 1;
    }
    save_probe(9, pass as u8);
    let invalid = write(0xff4f, 1);
    let rejected = dmg.end_frame_checked(&[write(0x9920, 0x43), invalid, write(0x9921, 0x55)]);
    if rejected.applied != 1 || rejected.status != FrameStatus::Unsupported(invalid.address) {
        finish(3);
    }
    if dmg.end_frame(&[write(0xff40, 0)]) != 1
        || dmg.end_frame(&[write(0x9922, 0x67), write(0xff40, 0x91)]) != 2
    {
        finish(3);
    }
    finish(2)
}

#[gb_rt::entry]
fn main() -> ! {
    wait_for_input();
    let case = unsafe { read_volatile(addr_of!(V02_CASE)) };
    if case == 2 {
        // gb-rt disabled interrupts and no other register owner exists.
        port_probe(unsafe { Dmg::claim() });
    }
    let bytes = match case {
        0 => &STACK_SCRIPT,
        1 => &INPUT_SCRIPT,
        _ => finish(3),
    };
    let Some(mut script) = FixedScript::linked(bytes) else {
        finish(3)
    };
    let origin = script.origin();
    // The test owns this static work RAM until cartridge reset.
    let vm = unsafe { &mut *addr_of_mut!(STORAGE) };
    vm.reset(0, origin);
    if case == 1 {
        vm.globals_mut()[7] = 16;
    }
    // gb-rt starts with interrupts disabled. Only this program accesses MMIO.
    let mut video = unsafe { Dmg::claim() };
    let mut pass = 0;
    let mut frame = 0;
    loop {
        let input = video.joypad();
        let result = vm.run_pass(&mut script, input, |step, state| {
            let mut event = [0u16; 16];
            event[0] = 1;
            event[1] = step.pc - origin;
            event[2] = u16::from(step.opcode);
            event[3] = u16::from(input);
            event[4] = u16::from(state.bank());
            if let Some((word, value)) = step.write {
                let (region, index) = match word {
                    Word::Global(i) => (1, i),
                    Word::Stack(i) => (2, u16::from(i)),
                };
                event[5] = region;
                event[6] = index;
                event[7] = value;
            }
            event[13] = pass;
            event[14] = frame;
            publish(state, &mut event);
        });
        let Ok(result) = result else { finish(3) };
        let mut event = [0u16; 16];
        event[0] = 2;
        event[11] = match result {
            Pass::Done => 0,
            Pass::Idle => 1,
            Pass::Busy => 2,
            Pass::Exception { code, .. } => {
                event[12] = u16::from(code);
                3
            }
        };
        event[13] = pass;
        event[14] = frame;
        publish(vm, &mut event);
        match result {
            Pass::Busy => {}
            Pass::Idle => {
                wait_for_input();
                let writes = [
                    VideoWrite {
                        address: VideoAddress::new(0x9900).unwrap(),
                        value: 0x35,
                    },
                    VideoWrite {
                        address: VideoAddress::new(0x9901).unwrap(),
                        value: 0x76,
                    },
                ];
                if video.end_frame(&writes) != writes.len() {
                    finish(3);
                }
                frame += 1;
            }
            _ => finish(2),
        }
        pass += 1;
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    finish(4)
}
