use rgb_hal::{Cartridge, RomAddress};
use rgb_vm::{Error, Pass, Vm, Word, INSTRUCTIONS_PER_PASS, STACK_WORDS};

struct Bytes<'a>(&'a [u8]);

impl Cartridge for Bytes<'_> {
    fn read_rom(&mut self, address: RomAddress) -> Option<u8> {
        self.0.get(usize::from(address.address())).copied()
    }
}

#[test]
fn stack_and_wait_matches_reference_boundaries() {
    let mut rom = Bytes(&[1, 0x12, 0x34, 0x13, 0xff, 0xff, 0, 7, 2, 1, 0x18, 0]);
    let mut vm = Vm::new(0, 0);
    let mut events = Vec::new();
    let result = vm.run_pass(&mut rom, 0, |step, vm| {
        events.push((step.pc, step.write, vm.stack().to_vec()));
    });
    assert_eq!(result, Ok(Pass::Idle));
    assert_eq!(
        events,
        [
            (0, Some((Word::Stack(0), 0x1234)), vec![0x1234]),
            (3, Some((Word::Global(7), 0x1234)), vec![0x1234]),
            (8, None, vec![]),
            (10, None, vec![]),
        ]
    );
    assert_eq!(vm.globals()[7], 0x1234);
    assert_eq!(vm.pc(), 11);
    assert_eq!(vm.run_pass(&mut rom, 0, |_, _| {}), Ok(Pass::Done));
    assert_eq!(vm.pc(), 11);
    assert_eq!(vm.step(&mut rom, 0), Err(Error::Finished));
}

#[test]
fn changing_input_equal_writes_and_exception_parameters() {
    let mut vm = Vm::new(0, 0);
    vm.globals_mut()[7] = 16;
    let mut rom = Bytes(&[
        0x54, 0, 0, 7, 0x18, 0x54, 0, 0, 7, 0x27, 2, 1, 0xab, 0xcd, 0,
    ]);
    let mut writes = Vec::new();
    assert_eq!(
        vm.run_pass(&mut rom, 16, |s, _| writes.extend(s.write)),
        Ok(Pass::Idle)
    );
    assert_eq!(
        vm.run_pass(&mut rom, 1, |s, _| writes.extend(s.write)),
        Ok(Pass::Exception {
            code: 1,
            parameters: 12,
            len: 2
        })
    );
    assert_eq!(writes, [(Word::Global(7), 16), (Word::Global(7), 1)]);
    assert_eq!(vm.pc(), 14);
}

#[test]
fn bounded_busy_pass_and_absolute_jump() {
    let mut vm = Vm::new(0, 0);
    let mut rom = Bytes(&[9, 0, 0]);
    let mut steps = 0;
    assert_eq!(vm.run_pass(&mut rom, 0, |_, _| steps += 1), Ok(Pass::Busy));
    assert_eq!(steps, INSTRUCTIONS_PER_PASS);
    assert_eq!(steps, 17);
    assert_eq!(vm.pc(), 0);
}

#[test]
fn constant_assignment_uses_wire_order_and_stack_relative_destination() {
    let mut vm = Vm::new(0, 0);
    let mut rom = Bytes(&[
        1, 0, 0, 0x14, 0xab, 0xcd, 0xff, 0xff, 0x14, 0x12, 0x34, 0x02, 0xff, 0,
    ]);
    assert_eq!(vm.run_pass(&mut rom, 0, |_, _| {}), Ok(Pass::Done));
    assert_eq!(vm.stack(), &[0xabcd]);
    assert_eq!(vm.globals()[767], 0x1234);
}

#[test]
fn rejected_instructions_preserve_state() {
    for (program, error) in [
        (&[0xff][..], Error::UnsupportedOpcode(0xff)),
        (&[2, 1], Error::StackUnderflow),
        (
            &[1, 0x12],
            Error::MissingByte {
                bank: 0,
                address: 2,
            },
        ),
        (&[0x13, 0xff, 0xff, 0, 0], Error::InvalidVariable(-1)),
        (&[0x14, 0, 7, 7, 0], Error::InvalidVariable(1792)),
        (&[0x54, 4, 0, 0], Error::InvalidJoypad(4)),
    ] {
        let mut vm = Vm::new(0, 0);
        assert_eq!(vm.step(&mut Bytes(program), 0), Err(error));
        assert_eq!(vm.pc(), 0);
        assert_eq!(vm.stack(), &[]);
        assert!(vm.globals().iter().all(|word| *word == 0));
    }
    let program = [1, 0, 1].repeat(STACK_WORDS + 1);
    let mut vm = Vm::new(0, 0);
    let mut rom = Bytes(&program);
    for _ in 0..STACK_WORDS {
        vm.step(&mut rom, 0).unwrap();
    }
    assert_eq!(vm.step(&mut rom, 0), Err(Error::StackOverflow));
    assert_eq!(usize::from(vm.pc()), STACK_WORDS * 3);
}

#[test]
fn jump_sets_an_absolute_big_endian_address_from_nonzero_pc() {
    let mut bytes = vec![0; 0x4040];
    bytes[0x4020..0x4023].copy_from_slice(&[0x09, 0x12, 0x34]);
    let mut vm = Vm::new(7, 0x4020);
    let jump = vm.step(&mut Bytes(&bytes), 0).unwrap();
    assert_eq!((jump.pc, jump.opcode), (0x4020, 0x09));
    assert_eq!((vm.bank(), vm.pc()), (7, 0x1234));
}

#[test]
fn resetting_a_finished_vm_reuses_storage_and_clears_script_state() {
    let mut rom = Bytes(&[1, 0x12, 0x34, 0, 0]);
    let mut vm = Vm::new(0, 0);
    vm.globals_mut()[767] = 123;
    assert_eq!(vm.run_pass(&mut rom, 0, |_, _| {}), Ok(Pass::Done));
    assert_eq!(vm.stack(), &[0x1234]);
    vm.reset(7, 4);
    assert_eq!((vm.bank(), vm.pc()), (7, 4));
    assert!(vm.globals().iter().all(|&word| word == 0));
    assert!(vm.stack().is_empty());
    assert_eq!(vm.step(&mut rom, 0).unwrap().pc, 4);
}

#[cfg(feature = "extended")]
#[test]
fn rejected_far_call_and_return_preserve_bank_stack_and_pc() {
    let mut rom = Bytes(&[0x12, 63, 0x0a, 0x34, 0x56, 7]);
    let mut vm = Vm::new(2, 0);
    vm.step(&mut rom, 0).unwrap();
    assert_eq!(vm.step(&mut rom, 0), Err(Error::StackOverflow));
    assert_eq!((vm.bank(), vm.pc(), vm.stack()), (2, 2, &[0; 63][..]));

    let mut rom = Bytes(&[0x01, 0x12, 0x34, 0x0b, 0]);
    vm.reset(3, 0);
    vm.step(&mut rom, 0).unwrap();
    assert_eq!(vm.step(&mut rom, 0), Err(Error::StackUnderflow));
    assert_eq!((vm.bank(), vm.pc(), vm.stack()), (3, 3, &[0x1234][..]));
}

#[cfg(feature = "extended")]
#[test]
fn bulk_operations_validate_both_spans_before_writing() {
    for code in [
        &[0x76, 0, 2, 0xca, 0xfe, 6, 0xff][..],
        &[0x77, 0, 2, 6, 0xff, 0, 0],
    ] {
        let mut vm = Vm::new(0, 0);
        let before = *vm.globals();
        assert_eq!(
            vm.step(&mut Bytes(code), 0),
            Err(Error::InvalidVariable(1791))
        );
        assert_eq!(vm.pc(), 0);
        assert_eq!(vm.globals(), &before);
    }
}

#[cfg(feature = "extended")]
#[test]
fn poll_consumes_the_loaded_flag_once() {
    let mut vm = Vm::new(0, 0);
    vm.mark_loaded();
    let mut rom = Bytes(&[0x2b, 0, 0, 0x2b, 0, 1, 0]);
    assert_eq!(vm.run_pass(&mut rom, 0, |_, _| {}), Ok(Pass::Done));
    assert_eq!(&vm.globals()[..2], &[1, 0]);
}
