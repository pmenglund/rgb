#![cfg(not(feature = "extended"))]

use rgb_hal::{Cartridge, FixedRomReader, RomAddress};
use rgb_vm::{Pass, Vm, INSTRUCTIONS_PER_PASS, STACK_WORDS};

struct Script<'a, const FIXED: bool> {
    origin: u16,
    bytes: &'a [u8],
}

impl<const FIXED: bool> Cartridge for Script<'_, FIXED> {
    fn fixed_rom() -> Option<FixedRomReader<Self>> {
        if FIXED {
            Some(|script| rgb_hal::FixedRom::new(script.origin, script.bytes).unwrap())
        } else {
            None
        }
    }

    fn read_rom(&mut self, location: RomAddress) -> Option<u8> {
        assert!(!FIXED, "the fixed scheduler fell back to individual reads");
        let index = location.address().checked_sub(self.origin)?;
        self.bytes.get(usize::from(index)).copied()
    }
}

// Compare the checked slice decoder with the ordered cartridge decoder after
// every instruction and again at each boundary, including faults with no event.
fn compare(origin: u16, bytes: &[u8]) {
    let mut ordered = Script::<false> { origin, bytes };
    let mut fixed = Script::<true> { origin, bytes };
    let mut reference = Vm::new(7, origin);
    let mut actual = Vm::new(7, origin);
    for pad in [0xab, 0, 0x67, 0xff, 1, 2] {
        let mut events = Vec::new();
        let wanted = reference.run_pass(&mut ordered, pad, |step, vm| {
            events.push((step, vm.pc(), vm.stack().to_vec(), *vm.globals()));
        });
        let mut events = events.into_iter();
        let got = actual.run_pass(&mut fixed, pad, |step, vm| {
            let (expected, pc, stack, globals) = events.next().expect("extra event");
            assert_eq!(step, expected);
            assert_eq!(vm.pc(), pc);
            assert_eq!(vm.stack(), stack);
            assert_eq!(vm.globals(), &globals);
        });
        assert!(events.next().is_none(), "missing event");
        assert_eq!(got, wanted, "script at {origin:04x}: {bytes:02x?}");
        assert_eq!(actual.pc(), reference.pc());
        assert_eq!(actual.bank(), reference.bank());
        assert_eq!(actual.stack(), reference.stack());
        assert_eq!(actual.globals(), reference.globals());
        if got.is_err() {
            break;
        }
        if got == Ok(Pass::Done) {
            assert_eq!(
                actual.run_pass(&mut fixed, pad, |_, _| panic!("repeated STOP")),
                got
            );
            break;
        }
    }
}

#[test]
fn every_opcode_and_truncated_operand_at_the_rom_boundary() {
    for opcode in 0..=255 {
        let script = [opcode, 0, 1, 0, 2, 0];
        for len in 0..=script.len() {
            compare(0x4000 - len.max(1) as u16, &script[..len]);
        }
    }
    for bytes in [
        &[0x13, 3, 0][..], // Invalid source before missing destination.
        &[0x13, 0xff, 0xff, 0],
        &[0x14, 0, 0, 3, 0],
        &[0x54, 4, 3, 0], // Invalid destination before invalid pad.
        &[0x54, 4, 0, 1],
        &[0x54, 3, 0, 1, 0],
        &[0x27, 255, 1],
    ] {
        compare(0x4000 - bytes.len() as u16, bytes);
    }
}

#[test]
fn relative_copies_repeated_writes_and_stack_limits_across_busy_passes() {
    let mut script = [1, 0x12, 0x34].repeat(STACK_WORDS);
    for suffix in [&[1, 0xab][..], &[1, 0xab, 0xcd], &[2, 65]] {
        compare(0x1200, &[&script[..], suffix].concat());
    }
    script.extend_from_slice(&[
        0x13, 0xff, 0xc0, 2, 0xff, // bottom of the stack to last global
        0x13, 2, 0xff, 0xff, 0xff, // last global to top
        0x14, 0xab, 0xcd, 0xff, 0xff, 0x13, 0xff, 0xff, 0xff, 0xfe, 0x13, 0xff, 0xff, 0xff, 0xfe,
        2, 64, 2, 0, 0,
    ]);
    compare(0x1200, &script);
    for count in [INSTRUCTIONS_PER_PASS - 1, INSTRUCTIONS_PER_PASS] {
        let mut script = [2, 0].repeat(count);
        script.extend_from_slice(&[0x18, 0]);
        compare(0, &script);
    }
}

#[test]
fn busy_pass_rechecks_the_next_pc_against_the_mapping() {
    let origin = 0x1200u16;
    let mut script = [2, 0].repeat(INSTRUCTIONS_PER_PASS - 1);
    for pc in [origin - 1, 0x1300, 0x4000, u16::MAX] {
        let [hi, lo] = pc.to_be_bytes();
        compare(origin, &[&script[..], &[9, hi, lo]].concat());
    }
    // A complete final instruction leaves the cursor exactly at the end.
    script.extend_from_slice(&[2, 0]);
    compare(origin, &script);
}

#[test]
fn jumps_waits_and_exceptions_rebase_the_cursor() {
    compare(0x1200, &[9, 0x12, 0, 0]);
    compare(0x1200, &[9, 0x11, 0xff]);
    compare(0x1200, &[9, 0xff, 0xff]);
    compare(
        0x1200,
        &[
            9, 0x12, 4, 0xff, 0x54, 0, 0, 7, 0x18, 0x54, 0, 0, 7, 0x27, 2, 0, 0xff, 0xff, 0x27, 1,
            5, 0xff, 0,
        ],
    );
}

#[test]
fn checked_variables_match_ordered_reads_writes_and_faults() {
    // Two distinct live stack words and a nonzero input on the first pass.
    let prefix = [1, 0x12, 0x34, 1, 0xab, 0xcd];
    for index in [i16::MIN, -3, -2, -1, 0, 767, 768, i16::MAX] {
        let [hi, lo] = index.to_be_bytes();
        for suffix in [
            &[0x13, hi, lo][..], // Invalid source takes precedence over truncation.
            &[0x13, hi, lo, 0],
            &[0x13, hi, lo, 3, 0], // Both operands may be invalid.
            &[0x13, 0xff, 0xff, hi, lo, 0x13, hi, lo, 0, 7, 0],
            &[0x14, 0xba, 0xdc, hi, lo, 0x13, hi, lo, 0xff, 0xfe, 0],
        ] {
            compare(0x1200, &[&prefix[..], suffix].concat());
        }
        for pad in [0, 1, 2, 3, 4, 255] {
            let input = [0x54, pad, hi, lo];
            compare(
                0x1200,
                &[&prefix[..], &input, &input, &[0x18], &input, &[0]].concat(),
            );
        }
    }
}

#[test]
fn assignments_commit_on_either_side_of_busy_and_idle() {
    // The last instruction of one slice and the first of the next both
    // access live stack slots. Include a self-copy and two equal writes.
    let mut script = vec![1, 0x12, 0x34, 1, 0xab, 0xcd];
    script.extend([2, 0].repeat(INSTRUCTIONS_PER_PASS - 3));
    script.extend_from_slice(&[
        0x13, 0xff, 0xfe, 2, 0xff, // bottom to global 767, then busy
        0x14, 0x12, 0x34, 0xff, 0xff, // overwrite the top
        0x13, 2, 0xff, 2, 0xff, // self-copy
    ]);
    script.extend([2, 0].repeat(INSTRUCTIONS_PER_PASS - 3));
    script.extend_from_slice(&[0x14, 0x12, 0x34, 2, 0xff]); // equal write, then busy
    for suffix in [
        &[0x13, 2, 0xff, 0xff, 0xfe, 0x18, 0x13, 0xff, 0xff, 0, 0, 0][..],
        &[0x13, 0xff, 0xfd, 0], // bad source precedes missing destination
        &[0x14, 0xff, 0xfd, 0], // constants have no source lookup
        &[0x13, 2, 0xff, 3, 0], // invalid destination after resumption
    ] {
        compare(0x1200, &[&script[..], suffix].concat());
    }
}

#[test]
fn stop_is_observed_once_before_restart_on_each_compact_path() {
    fn run<const FIXED: bool>() {
        for n in [INSTRUCTIONS_PER_PASS - 1, INSTRUCTIONS_PER_PASS] {
            let mut bytes = [2, 0].repeat(n);
            bytes.extend([0, 0x18, 0]);
            let mut cart = Script::<FIXED> {
                origin: 0,
                bytes: &bytes,
            };
            let mut vm = Vm::new(0, 0);
            let mut pcs = Vec::new();
            let mut observe = |step: rgb_vm::Step, _: &Vm| pcs.push(step.pc);
            if n == INSTRUCTIONS_PER_PASS {
                assert_eq!(vm.run_pass(&mut cart, 0, &mut observe), Ok(Pass::Busy));
            }
            assert_eq!(vm.run_pass(&mut cart, 0, &mut observe), Ok(Pass::Done));
            let stop = (2 * n) as u16;
            assert_eq!(pcs, (0..=stop).step_by(2).collect::<Vec<_>>());
            assert_eq!(vm.pc(), stop);

            // A completed script must not even request the fixed mapping.
            // This origin would fail the test cartridge's checked constructor.
            cart.origin = 0x4000;
            assert_eq!(
                vm.run_pass(&mut cart, 0, |_, _| panic!("second STOP")),
                Ok(Pass::Done)
            );
            cart.origin = 0;
            vm.start_script(0, stop + 1);
            assert_eq!(vm.run_pass(&mut cart, 0, |_, _| {}), Ok(Pass::Idle));
            assert_eq!(vm.run_pass(&mut cart, 0, |_, _| {}), Ok(Pass::Done));
            assert_eq!(vm.pc(), stop + 2);
        }
    }
    run::<true>();
    run::<false>();
}
