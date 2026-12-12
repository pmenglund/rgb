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

#[test]
fn launching_a_second_script_keeps_globals_and_discards_the_previous_stack() {
    let mut vm = Vm::new(0, 0);
    vm.globals_mut()[rgb_vm::GLOBAL_WORDS - 1] = 123;
    let mut rom = Bytes(&[
        0x14, 0xab, 0xcd, 0, 7, 1, 0x12, 0x34, 0, // set global 7, push, stop
        2, 1, // popping the old stack must fail
        1, 0, 1, 0x13, 0, 7, 0xff, 0xff, 2, 1, 0, // push, copy global 7 to top, pop, stop
    ]);
    assert_eq!(vm.run_pass(&mut rom, 0, |_, _| {}), Ok(Pass::Done));
    assert_eq!(vm.stack(), &[0x1234]);
    vm.start_script(6, 9);
    assert_eq!((vm.bank(), vm.pc()), (6, 9));
    assert_eq!(vm.globals()[rgb_vm::GLOBAL_WORDS - 1], 123);
    assert!(vm.stack().is_empty());
    assert_eq!(vm.step(&mut rom, 0), Err(Error::StackUnderflow));
    assert_eq!(vm.pc(), 9);
    vm.start_script(7, 11);
    vm.step(&mut rom, 0).unwrap();
    assert_eq!(vm.stack(), &[1]);
    vm.step(&mut rom, 0).unwrap();
    assert_eq!(vm.stack(), &[0xabcd]);
    assert_eq!(vm.run_pass(&mut rom, 0, |_, _| {}), Ok(Pass::Done));
    assert!(vm.stack().is_empty());
    assert_eq!(vm.globals()[7], 0xabcd);
}

#[cfg(feature = "extended")]
#[test]
fn script_launch_preserves_the_game_until_cold_reset() {
    let mut vm = Vm::new(0, 0);
    vm.actors_mut()[0].x = 128;
    vm.events_mut().input_slots[0] = 2;
    vm.world_mut().scroll = [8, -4];
    vm.scenes_mut().current = [3, 0, 64];
    vm.ui_mut().x = 12;
    vm.mark_loaded();

    vm.start_script(1, 0);
    assert_eq!({ vm.actors()[0].x }, 128);
    assert_eq!(vm.events().input_slots[0], 2);
    assert_eq!(vm.world_mut().scroll, [8, -4]);
    assert_eq!(vm.scenes().current, [3, 0, 64]);
    assert_eq!(vm.ui().x, 12);
    let mut poll = Bytes(&[0x2b, 0, 0, 0]);
    assert_eq!(vm.run_pass(&mut poll, 0, |_, _| {}), Ok(Pass::Done));
    assert_eq!(vm.globals()[0], 1);

    vm.reset(0, 0);
    assert_eq!({ vm.actors()[0].x }, 0);
    assert_eq!(vm.events().input_slots[0], 0);
    assert_eq!(vm.world_mut().scroll, [0, 0]);
    assert_eq!(vm.scenes().current, [0, 0, 0]);
    assert_eq!(vm.ui().x, 0);
}

#[cfg(feature = "extended")]
#[test]
fn replacing_an_active_child_completes_its_join_handle() {
    let mut vm = Vm::new(0, 0);
    let mut rom = Bytes(&[
        0x0e, 0, 0, 6, 0, 10, 0, // launch a child with its handle in global 6
        0x16, 0, 6, 0, // join the child and stop
    ]);
    vm.step(&mut rom, 0).unwrap();
    assert_eq!(vm.globals()[6], 2);
    vm.start_script(0, 7);
    assert_eq!(vm.globals()[6], 0x8002);
    assert_eq!(vm.run_pass(&mut rom, 0, |_, _| {}), Ok(Pass::Done));
    vm.reset(0, 0);
    vm.step(&mut rom, 0).unwrap();
    vm.reset(0, 0);
    assert_eq!(vm.globals()[6], 0);
}

#[cfg(feature = "extended")]
#[test]
fn child_arguments_snapshot_handles_and_stack_aliases_before_launch() {
    // The first child gets context 2. Its first stack word is addressable
    // before launch, and may be a source later in the same argument list.
    let child_base = (rgb_vm::GLOBAL_WORDS + 14 * STACK_WORDS) as u16;
    for count in [0u8, 1, 2, 4, 5, 64] {
        let mut vm = Vm::new(0, 0);
        vm.globals_mut()[6] = 99;
        let mut code = vec![0x14, 0xab, 0xcd];
        code.extend(child_base.to_be_bytes());
        let child = 5 + 7 + count * 2 + 1;
        code.extend([0x0e, count, 0, 6, 0, child, 0]);
        let mut expected = Vec::new();
        for i in 0..count {
            let (source, value) = if i == 0 {
                (6, 2) // read the new handle
            } else if i == 1 {
                (child_base, 0xabcd) // still see the old first argument slot
            } else {
                let source = 10 + u16::from(i);
                vm.globals_mut()[usize::from(source)] = source;
                (source, source)
            };
            code.extend(source.to_le_bytes());
            expected.push(value);
        }
        code.extend([0, 0]); // parent and child STOP
        let mut seen = false;
        let pass = vm.run_pass(&mut Bytes(&code), 0, |step, vm| {
            if vm.context_id() == 2 {
                assert_eq!(step.pc, u16::from(child));
                assert_eq!(vm.stack(), expected);
                seen = true;
            }
        });
        assert_eq!(pass, Ok(Pass::Done));
        assert!(seen);
        assert_eq!(vm.globals()[6], 0x8002);
    }
}

#[cfg(feature = "extended")]
#[test]
fn malformed_child_arguments_do_not_publish_a_handle_or_consume_a_context() {
    for count in [1u8, 4, 5, 64, 65] {
        let mut vm = Vm::new(0, 0);
        vm.globals_mut()[6] = 99;
        let mut code = vec![0x0e, count, 0, 6, 0, 7, 0];
        code.resize(7 + 2 * usize::from(count) - 1, 0);
        let missing = Error::MissingByte {
            bank: 0,
            address: code.len() as u16,
        };
        for error in [missing, Error::InvalidVariable(1792)] {
            let expected = if count > 64 {
                Error::StackOverflow
            } else {
                error
            };
            assert_eq!(vm.step(&mut Bytes(&code), 0), Err(expected));
            assert_eq!((vm.pc(), vm.globals()[6]), (0, 99));
            code.push(7); // last source in little-endian order is now 0x0700
        }
        vm.step(&mut Bytes(&[0x0e, 0, 0, 6, 0, 7, 0, 0]), 0)
            .unwrap();
        assert_eq!(vm.globals()[6], 2);
    }
}

struct ObservedRom<'a> {
    origin: u16,
    bytes: &'a [u8],
    reads: Vec<(u8, u16)>,
}

impl Cartridge for ObservedRom<'_> {
    fn read_rom(&mut self, location: RomAddress) -> Option<u8> {
        self.reads
            .push((location.mapped_bank(), location.address()));
        let offset = location.address().checked_sub(self.origin)?;
        self.bytes.get(usize::from(offset)).copied()
    }
}

#[test]
fn host_decoder_uses_the_cartridge_word_reader_even_with_native_features() {
    struct WordRom;

    impl Cartridge for WordRom {
        fn read_rom(&mut self, location: RomAddress) -> Option<u8> {
            assert_eq!(location.address(), 0);
            Some(1) // PUSH_CONST
        }

        fn read_rom_be_u16(&mut self, start: RomAddress) -> Result<u16, u16> {
            assert_eq!(start.address(), 1);
            Ok(0x1234)
        }
    }

    let mut vm = Vm::new(0, 0);
    vm.step(&mut WordRom, 0).unwrap();
    assert_eq!(vm.stack(), &[0x1234]);
    assert_eq!(vm.pc(), 3);
}

#[test]
fn operands_cross_rom_windows_in_order_and_stop_at_the_first_missing_byte() {
    for (origin, bytes, missing, reads) in [
        (
            0x3ffe,
            &[1, 0x12, 0x34][..],
            None,
            vec![(0, 0x3ffe), (0, 0x3fff), (7, 0x4000)],
        ),
        (
            0x3ffe,
            &[1][..],
            Some(0x3fff),
            vec![(0, 0x3ffe), (0, 0x3fff)],
        ),
        (
            0x3ffe,
            &[1, 0x12][..],
            Some(0x4000),
            vec![(0, 0x3ffe), (0, 0x3fff), (7, 0x4000)],
        ),
        (
            0x7ffe,
            &[1, 0x12][..],
            Some(0x8000),
            vec![(7, 0x7ffe), (7, 0x7fff)],
        ),
        (0x7fff, &[1][..], Some(0x8000), vec![(7, 0x7fff)]),
    ] {
        let mut rom = ObservedRom {
            origin,
            bytes,
            reads: vec![],
        };
        let mut vm = Vm::new(7, origin);
        vm.globals_mut()[7] = 42;
        let result = vm.step(&mut rom, 0);
        assert_eq!(rom.reads, reads);
        if let Some(address) = missing {
            assert_eq!(result, Err(Error::MissingByte { bank: 7, address }));
            assert_eq!(vm.pc(), origin);
            assert!(vm.stack().is_empty());
        } else {
            assert_eq!(result.unwrap().write, Some((Word::Stack(0), 0x1234)));
            assert_eq!(vm.pc(), 0x4001);
        }
        assert_eq!(vm.globals()[7], 42);
    }
}

#[test]
fn decoding_only_reads_the_bytes_needed_by_the_instruction() {
    for (bytes, reads) in [
        (&[0][..], 1),
        (&[0xff][..], 1), // unsupported in both builds
        // Only the extended VM reads a projectile operand after 0x80.
        (&[0x80][..], if cfg!(feature = "extended") { 2 } else { 1 }),
        (&[0x27, 2, 1, 0xab, 0xcd][..], 3),
        (&[0x13, 0xff, 0xff, 0, 0][..], 3), // invalid source before destination
    ] {
        let mut rom = ObservedRom {
            origin: 0,
            bytes,
            reads: vec![],
        };
        let mut vm = Vm::new(0, 0);
        let _ = vm.step(&mut rom, 0);
        assert_eq!(rom.reads, (0..reads).map(|i| (0, i)).collect::<Vec<_>>());
    }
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

#[cfg(feature = "extended")]
#[test]
fn fixed_operand_blocks_match_ordered_reads_at_every_truncation() {
    use std::cell::Cell;

    struct Mapped<'a> {
        bytes: &'a [u8],
        blocks: Cell<usize>,
    }

    impl Cartridge for Mapped<'_> {
        fn read_rom(&mut self, location: RomAddress) -> Option<u8> {
            self.bytes.get(usize::from(location.address())).copied()
        }

        fn fixed_operands<const N: usize>(&self, address: u16) -> Option<[u8; N]> {
            let bytes = self.bytes.get(usize::from(address)..)?.get(..N)?;
            self.blocks.set(self.blocks.get() + 1);
            bytes.try_into().ok()
        }
    }

    fn run(rom: &mut impl Cartridge) -> (Result<rgb_vm::Step, Error>, u16, [u16; 4]) {
        let mut vm = Vm::new(3, 0);
        vm.globals_mut()[..4].copy_from_slice(&[1, 2, 42, 0]);
        let result = vm.step(rom, 0);
        (result, vm.pc(), vm.globals()[..4].try_into().unwrap())
    }

    for program in [
        &[0x14, 0x12, 0x34, 0, 1][..],
        &[0x13, 0, 1, 0, 3],
        &[0x28, 0, 2, 0, 0],
        &[0x29, 0, 1, 0, 3],
        &[0x29, 0xff, 0xff, 0, 3], // Invalid source before a truncated destination.
        &[0x13, 0, 2, 0x03, 0],    // Absolute stack index.
        &[0x06, 0, 1, 7, 1, 0, 3],
        &[0x06, 0x7f, 0xff, 7, 1, 0, 3],
        &[0x0f, 0, 0, 33, 0, 1, 0, 2, 4],
        &[0x1a, 0, 0, 33, 0, 42, 0, 2, 1],
        &[0x1a, 1, 0, 33, 0, 42, 0, 2, 1], // Underflow precedes comparison.
    ] {
        for end in 0..=program.len() {
            let bytes = &program[..end];
            let mut mapped = Mapped {
                bytes,
                blocks: Cell::new(0),
            };
            assert_eq!(run(&mut mapped), run(&mut Bytes(bytes)), "{bytes:02x?}");
            if end == program.len() {
                assert_eq!(mapped.blocks.get(), 1);
            }
        }
    }
}

#[cfg(feature = "extended")]
#[test]
fn word_transfer_reads_the_last_byte_before_reporting_the_missing_high_byte() {
    struct LastByte(Vec<(u8, u16)>);
    impl Cartridge for LastByte {
        fn read_rom(&mut self, at: RomAddress) -> Option<u8> {
            self.0.push((at.mapped_bank(), at.address()));
            match at.address() {
                0x7fff => Some(0x34),
                n => [0x06, 0x7f, 0xff, 7, 1, 0, 3].get(usize::from(n)).copied(),
            }
        }
    }
    let mut vm = Vm::new(3, 0);
    let mut rom = LastByte(vec![]);
    assert_eq!(
        vm.step(&mut rom, 0),
        Err(Error::MissingByte {
            bank: 7,
            address: 0x8000
        })
    );
    assert_eq!(rom.0.last(), Some(&(7, 0x7fff)));
    assert_eq!((vm.pc(), vm.bank(), vm.globals()[3]), (0, 3, 0));
}
