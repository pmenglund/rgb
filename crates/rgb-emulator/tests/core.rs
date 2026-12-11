use rgb_emulator::{Fault, LoadError, Machine, Registers, Step, DMG_ENTRY};

fn checksum(rom: &mut [u8]) {
    let sum: u16 = rom[0x134..=0x14c].iter().map(|v| *v as u16 + 1).sum();
    rom[0x14d] = (0u16.wrapping_sub(sum)) as u8;
}

fn cartridge(code: &[u8], banked: bool) -> Vec<u8> {
    let mut bytes = vec![0; if banked { 131072 } else { 32768 }];
    for (id, bank) in bytes.chunks_mut(0x4000).enumerate() {
        bank[0] = id as u8;
        bank[0x3fff] = 0xa0 + id as u8;
    }
    if banked {
        bytes[0x147] = 0x19;
        bytes[0x148] = 2;
    }
    assert!(code.len() <= 0x34);
    bytes[0x100..0x100 + code.len()].copy_from_slice(code);
    checksum(&mut bytes);
    bytes
}

fn machine(code: &[u8]) -> Machine {
    Machine::load(cartridge(code, false), DMG_ENTRY).unwrap()
}

fn run(m: &mut Machine, instructions: usize) {
    for _ in 0..instructions {
        assert_eq!(m.step(), Ok(Step::Instruction));
    }
}

#[test]
fn entry_and_reset_restore_dmg_profile() {
    let code = [0x3e, 7, 0xea, 0, 0x20, 0xea, 0, 0xc0, 0xe0, 5, 0xfb, 0x76];
    let mut m = Machine::load(cartridge(&code, true), DMG_ENTRY).unwrap();
    let initial = Registers {
        a: 1,
        f: 0xb0,
        bc: 0x13,
        de: 0xd8,
        hl: 0x14d,
        sp: 0xfffe,
        pc: 0x100,
        ime: false,
    };
    assert_eq!(m.registers(), initial);
    m.set_buttons(0xff);
    run(&mut m, 6);
    assert_eq!((m.bank(), m.peek(0xc000), m.peek(0xff05)), (7, 7, 7));
    assert!(m.registers().ime);
    m.reset();
    assert_eq!(m.registers(), initial);
    assert_eq!((m.cycles(), m.bank(), m.buttons()), (0, 1, 0));
    for (address, value) in [
        (0xc000, 0),
        (0xff00, 0xcf),
        (0xff04, 0xab),
        (0xff05, 0),
        (0xff07, 0xf8),
        (0xff0f, 0xe1),
        (0xff40, 0x91),
        (0xff47, 0xfc),
        (0xffff, 0),
    ] {
        assert_eq!(m.peek(address), value);
    }
    run(&mut m, 1);
    let mut zero = cartridge(&[], false);
    zero[0x134] = zero[0x14d];
    checksum(&mut zero);
    m.replace(zero, DMG_ENTRY).unwrap();
    assert_eq!(m.registers().f, 0x80);
    assert_eq!(m.cycles(), 0);
}

#[test]
fn invalid_replacement_preserves_running_machine() {
    let mut m = machine(&[0x3e, 0x5a, 0x3c]);
    run(&mut m, 1);
    let saved = m.registers();
    let valid = cartridge(&[], false);
    let mut cases = vec![
        (vec![0; 0x14f], LoadError::ShortHeader),
        (
            valid[..0x150].to_vec(),
            LoadError::InvalidCapacity {
                code: 0,
                bytes: 0x150,
            },
        ),
    ];
    for (offset, value, error) in [
        (0x143, 0xc0, LoadError::CgbOnly),
        (0x147, 1, LoadError::UnsupportedMapper(1)),
        (
            0x148,
            2,
            LoadError::InvalidCapacity {
                code: 2,
                bytes: 32768,
            },
        ),
        (0x149, 2, LoadError::UnsupportedRam(2)),
    ] {
        let mut bad = valid.clone();
        bad[offset] = value;
        checksum(&mut bad);
        cases.push((bad, error));
    }
    let mut bad = valid.clone();
    bad[0x14d] ^= 1;
    cases.push((bad, LoadError::HeaderChecksum));
    assert_eq!(
        m.replace(valid.clone(), "cgb-entry-v1"),
        Err(LoadError::UnsupportedProfile)
    );
    for (bytes, error) in cases {
        assert_eq!(m.replace(bytes, DMG_ENTRY), Err(error));
        assert_eq!((m.registers(), m.cycles()), (saved, 8));
    }
    run(&mut m, 1);
    assert_eq!(m.registers().a, 0x5b);
    let mut dual = valid;
    dual[0x143] = 0x80;
    checksum(&mut dual);
    m.replace(dual, DMG_ENTRY).unwrap();
}

#[test]
fn mbc5_selects_all_banks_including_zero_and_ignores_unwired_lines() {
    for banked in [false, true] {
        // Load A with the selected bank, write both control registers, then read banked ROM.
        for value in [0, 1, 2, 3, 4, 5, 6, 7, 0xff] {
            let mut m = Machine::load(
                cartridge(
                    &[
                        0x3e, value, 0xea, 0xff, 0x2f, 0xea, 0x00, 0x30, 0xfa, 0, 0x40,
                    ],
                    banked,
                ),
                DMG_ENTRY,
            )
            .unwrap();
            assert_eq!(m.peek(0x4000), 1);
            run(&mut m, 4);
            let bank = if banked { value & 7 } else { 1 };
            assert_eq!((m.peek(0), m.peek(0x3fff)), (0, 0xa0));
            assert_eq!(
                (m.bank(), m.registers().a, m.peek(0x7fff)),
                (bank, bank, 0xa0 + bank)
            );
        }
    }
}

#[test]
fn echo_ram_vram_oam_hram_and_unmapped_regions() {
    for (address, alias, expected) in [
        (0xe000u16, 0xc000, 0x55),
        (0xddff, 0xfdff, 0x55),
        (0x8000, 0x8000, 0x55),
        (0x9fff, 0x9fff, 0x55),
        (0xfe9f, 0xfe9f, 0x55),
        (0xff80, 0xff80, 0x55),
        (0xfea0, 0xfea0, 0xff),
        (0xa000, 0xa000, 0xff),
    ] {
        let [lo, hi] = address.to_le_bytes();
        // Disable the LCD first so the CPU owns both video buses.
        let mut m = machine(&[0xaf, 0xe0, 0x40, 0x3e, 0x55, 0xea, lo, hi]);
        run(&mut m, 4);
        assert_eq!(m.peek(alias), expected);
        assert_eq!(m.cycles(), 16 + 24);
    }
}

#[test]
fn button_matrix_only_requests_interrupt_on_selected_falling_edge() {
    let mut m = machine(&[
        0x3e, 0x30, 0xe0, 0, 0x3e, 0x20, 0xe0, 0, 0xaf, 0xe0, 0x0f, 0x3e, 0x10, 0xe0, 0,
    ]);
    run(&mut m, 2);
    m.set_buttons(0x81);
    assert_eq!((m.peek(0xff00), m.peek(0xff0f)), (0xff, 0xe1));
    run(&mut m, 2);
    assert_eq!((m.peek(0xff00), m.peek(0xff0f)), (0xee, 0xf1));
    run(&mut m, 2);
    m.set_buttons(0x81);
    assert_eq!(m.peek(0xff0f), 0xe0);
    run(&mut m, 2);
    assert_eq!((m.peek(0xff00), m.peek(0xff0f)), (0xd7, 0xf0));
}

#[test]
fn original_program_reads_a_then_services_timer_and_returns() {
    let mut rom = cartridge(
        &[
            0x3e, 0x10, 0xe0, 0, // select action buttons
            0xf0, 0, 0xea, 0, 0xc0, // save active-low input
            0x3e, 4, 0xea, 0xff, 0xff, // enable only the timer interrupt
            0x3e, 0x42, 0xe0, 6, // set modulo
            0x3e, 0xff, 0xe0, 5, // overflow on first edge
            0x3e, 5, 0xe0, 7, // enable timer at 16 T-cycles
            0xfb, 0x76, // EI, HALT
            0x3e, 0x99, 0xea, 2, 0xc0, // reached after RETI
        ],
        false,
    );
    rom[0x50..0x56].copy_from_slice(&[0x3e, 0x77, 0xea, 1, 0xc0, 0xd9]);
    let mut m = Machine::load(rom, DMG_ENTRY).unwrap();
    m.set_buttons(0x10);
    run(&mut m, 14);
    assert_eq!(m.peek(0xc000), 0xde);
    assert_eq!(m.registers().pc, 0x11c);
    let mut steps = vec![];
    for _ in 0..6 {
        let step = m.step().unwrap();
        steps.push(step);
        if step != Step::Halted {
            break;
        }
    }
    assert_eq!(steps.last(), Some(&Step::Interrupt { vector: 0x50 }));
    assert_eq!(m.registers().sp, 0xfffc);
    assert_eq!((m.peek(0xfffd), m.peek(0xfffc)), (1, 0x1c));
    assert_eq!(m.peek(0xff0f) & 4, 0);
    run(&mut m, 3);
    assert_eq!(m.registers().pc, 0x11c);
    assert!(m.registers().ime);
    run(&mut m, 2);
    assert_eq!((m.peek(0xc001), m.peek(0xc002)), (0x77, 0x99));
}

#[test]
fn faults_are_sticky_until_reset() {
    let mut m = machine(&[0, 0xd3]);
    run(&mut m, 1);
    let fault = Fault {
        pc: 0x101,
        opcode: 0xd3,
        last_frame: None,
    };
    assert_eq!(m.step(), Err(fault));
    assert_eq!(m.step(), Err(fault));
    assert_eq!((m.registers().pc, m.cycles()), (0x101, 8));
    m.reset();
    run(&mut m, 1);
}

#[test]
fn all_opcode_timings_match_the_independent_table() {
    // gbdev/gb-opcodes Opcodes.json at 376f61c86fdac2048f7ce5fe838ae756b306017e
    // CC0-1.0. Rows 0–15 have Z/C clear, 16–31 set, 32–47 are CB opcodes.
    let cases: Vec<u64> = include_str!("cycles.txt")
        .split_whitespace()
        .map(|s| s.parse().unwrap())
        .collect();
    assert_eq!(cases.len(), 3 * 256);
    for (index, expected) in cases.into_iter().enumerate() {
        let opcode = index as u8;
        let group = index / 256;
        if group < 2 && opcode == 0xcb {
            continue;
        }
        let mut m = if group == 2 {
            machine(&[0, 0xcb, opcode])
        } else {
            // OR A clears Z and C for nonzero entry A. NOP retains Z and C.
            machine(&[if group == 0 { 0xb7 } else { 0 }, opcode, 0, 0])
        };
        run(&mut m, 1);
        let result = m.step();
        if expected == 0 {
            assert_eq!(result.unwrap_err().opcode, opcode);
        } else {
            assert_eq!(result, Ok(Step::Instruction));
            assert_eq!(
                m.cycles() - 4,
                expected,
                "group {group} opcode {opcode:#04x}"
            );
            assert_eq!(m.registers().f & 15, 0);
        }
    }
}

#[test]
fn alu_carries_decimal_adjust_and_signed_sp_offsets() {
    let mut m = machine(&[
        0x3e, 0x99, 0xc6, 1, 0x27, // 99 + 1 in BCD
        0xde, 0, 0x27, // subtract carry, then BCD adjust
        0x31, 1, 0, 0xf8, 0xff, 0xe8, 0xfe, // SP + negative offsets
    ]);
    run(&mut m, 3);
    assert_eq!((m.registers().a, m.registers().f), (0, 0x90));
    run(&mut m, 2);
    assert_eq!((m.registers().a, m.registers().f), (0x99, 0x50));
    run(&mut m, 2);
    assert_eq!(
        (m.registers().hl, m.registers().sp, m.registers().f),
        (0, 1, 0x30)
    );
    run(&mut m, 1);
    assert_eq!((m.registers().sp, m.registers().f), (0xffff, 0));
}

#[test]
fn cb_memory_rotate_bit_set_reset_and_stack_flags() {
    let mut m = machine(&[
        0x21, 0, 0xc0, 0x36, 0x80, 0xcb, 0x06, 0xcb, 0x46, 0xcb, 0xfe, 0xcb, 0x86, 0x01, 0xff,
        0x12, 0xc5, 0xf1,
    ]);
    run(&mut m, 3);
    assert_eq!((m.peek(0xc000), m.registers().f), (1, 0x10));
    run(&mut m, 1);
    assert_eq!((m.peek(0xc000), m.registers().f), (1, 0x30));
    run(&mut m, 2);
    assert_eq!((m.peek(0xc000), m.registers().f), (0x80, 0x30));
    run(&mut m, 3);
    assert_eq!(
        (m.registers().a, m.registers().f, m.registers().sp),
        (0x12, 0xf0, 0xfffe)
    );
}

#[test]
fn interrupt_priority_ei_delay_di_cancellation_and_reti() {
    let mut rom = cartridge(
        &[
            0x3e, 5, 0xe0, 0x0f, 0xea, 0xff, 0xff, 0xfb, 0xf3, 0xfb, 0x04,
        ],
        false,
    );
    rom[0x40] = 0xd9;
    let mut m = Machine::load(rom, DMG_ENTRY).unwrap();
    run(&mut m, 5);
    assert!(!m.registers().ime);
    run(&mut m, 1);
    assert!(!m.registers().ime);
    run(&mut m, 1);
    assert!(m.registers().ime);
    assert_eq!(m.registers().bc, 0x113);
    let before = m.cycles();
    assert_eq!(m.step(), Ok(Step::Interrupt { vector: 0x40 }));
    assert_eq!(m.cycles() - before, 20);
    assert_eq!(m.peek(0xff0f), 0xe4);
    assert!(!m.registers().ime);
    run(&mut m, 1);
    assert_eq!(m.step(), Ok(Step::Interrupt { vector: 0x50 }));
}

#[test]
fn halt_bug_repeats_the_opcode_as_the_first_operand() {
    let mut m = machine(&[0x3e, 1, 0xea, 0xff, 0xff, 0x76, 0x3e, 0x99]);
    run(&mut m, 4);
    assert_eq!((m.registers().a, m.registers().pc), (0x3e, 0x107));
}

#[test]
fn halted_cpu_ticks_until_joypad_wakes_it_without_ime() {
    let mut m = machine(&[0x3e, 0x10, 0xea, 0xff, 0xff, 0x76, 0x3c]);
    run(&mut m, 3);
    let before = m.cycles();
    assert_eq!(m.step(), Ok(Step::Halted));
    assert_eq!(m.cycles(), before + 4);
    m.set_buttons(1);
    run(&mut m, 1);
    assert_eq!(m.registers().a, 0x11);
}

#[test]
fn stop_suspends_clock_until_selected_button() {
    let mut m = machine(&[0x3e, 0x20, 0xe0, 0, 0x10, 0, 0x3c]);
    run(&mut m, 3);
    let before = m.cycles();
    m.set_buttons(0x10);
    assert_eq!(m.step(), Ok(Step::Stopped));
    assert_eq!(m.cycles(), before);
    assert_eq!(m.peek(0xff04), 0);
    m.set_buttons(1);
    run(&mut m, 1);
    assert_eq!(m.registers().a, 0x21);
}

#[test]
fn pending_interrupt_after_ei_halt_returns_to_halt() {
    let mut rom = cartridge(&[0x3e, 1, 0xea, 0xff, 0xff, 0xfb, 0x76, 0x3c], false);
    rom[0x40] = 0xd9;
    let mut m = Machine::load(rom, DMG_ENTRY).unwrap();
    run(&mut m, 4);
    assert_eq!(m.step(), Ok(Step::Interrupt { vector: 0x40 }));
    assert_eq!((m.peek(0xfffd), m.peek(0xfffc)), (1, 6));
    run(&mut m, 1);
    assert_eq!(m.registers().pc, 0x106);
    run(&mut m, 1);
    assert_eq!(m.step(), Ok(Step::Halted));
    assert_eq!(m.registers().pc, 0x107);
}

#[test]
fn double_speed_halt_waits_through_hblank_and_resumes_at_vblank() {
    use rgb_emulator::CGB_ENTRY;
    let mut rom = cartridge(
        &[
            0x3e, 1, 0xe0, 0x4d, 0x10, 0, // Switch to double speed.
            0xaf, 0xe0, 0x0f, 0x3e, 1, 0xea, 0xff, 0xff, // Enable only VBlank.
            0x3e, 0x80, 0xe0, 0x55, 0xfb, 0, 0x76, // Arm HBlank DMA, EI, NOP, HALT.
        ],
        false,
    );
    rom[0x143] = 0xc0;
    checksum(&mut rom);
    let mut fast = Machine::load(rom.clone(), CGB_ENTRY).unwrap();
    let mut split = Machine::load(rom, CGB_ENTRY).unwrap();
    for m in [&mut fast, &mut split] {
        assert_eq!(m.advance(0, 9000, || false).unwrap_err().elapsed, 9000);
        assert_eq!(m.cycle_width(), 2);
        assert_eq!(m.step(), Ok(Step::Halted));
    }
    let remaining = 144 * 456 + 10 - fast.cycles();
    assert_eq!(
        fast.advance(0, remaining, || false).unwrap_err().elapsed,
        remaining
    );
    for _ in 0..remaining / 2 {
        assert_eq!(split.advance(0, 2, || false).unwrap_err().elapsed, 2);
    }
    assert_eq!(split.cycles(), 144 * 456 + 10);
    assert_eq!(split.vblank_interrupts(), 1);
    assert_eq!(split.registers().pc, 0x40);
    assert_eq!(split.registers(), fast.registers());
    assert_eq!(split.peek(0xff55), 0); // HALT skipped each HBlank.
    for address in 0..=u16::MAX {
        assert_eq!(split.peek(address), fast.peek(address), "{address:04x}");
    }
}

#[test]
fn color_entry_speed_round_trip_and_frame_clock_survive_split_execution() {
    use rgb_emulator::{CGB_ENTRY, FRAME_CYCLES};
    let mut rom = cartridge(
        &[
            0x3e, 1, 0xe0, 0x4d, 0x10, 0, // Normal to double
            0xe0, 0x4d, 0, 0x10, 0, // An odd number of fast cycles before switching back
            0x18, 0xfe,
        ],
        false,
    );
    assert!(matches!(
        Machine::load(rom.clone(), CGB_ENTRY),
        Err(LoadError::UnsupportedProfile)
    ));
    rom[0x143] = 0xc0;
    checksum(&mut rom);
    let mut m = Machine::load(rom.clone(), CGB_ENTRY).unwrap();
    let initial = m.registers();
    assert_eq!(
        (initial.a, initial.f, initial.bc, initial.de, initial.hl),
        (0x11, 0x80, 0, 0xff56, 13)
    );
    run(&mut m, 3);
    let before = m.cycles();
    for _ in 0..2050 {
        assert_eq!(m.step(), Ok(Step::Stalled));
    }
    assert_eq!(m.cycles() - before, 8200);
    assert_eq!(m.peek(0xff04), 0);
    assert_eq!(m.peek(0xff4d), 0xfe);
    run(&mut m, 3);
    assert_eq!(m.cycles() - before, 8210);
    let mut split = Machine::load(rom, CGB_ENTRY).unwrap();
    for frame in 1..=2 {
        assert_eq!(m.advance(0, FRAME_CYCLES + 4, || false), Ok(frame));
        while split.frames() < frame {
            let _ = split.advance(0, split.cycle_width(), || false);
            assert!(split.cycles() <= frame * FRAME_CYCLES + 4);
        }
        assert_eq!(m.cycles(), frame * FRAME_CYCLES + 2);
        assert_eq!(m.peek(0xff4d), 0x7e);
        assert_eq!(split.cycles(), m.cycles());
        assert_eq!(split.registers(), m.registers());
    }
    m.reset();
    assert_eq!(m.registers(), initial);
    assert!(m.is_cgb());
}

#[test]
fn mbc5_512k_takes_five_bank_bits_and_rejects_mismatched_capacity() {
    let mut rom = cartridge(&[0x3e, 0xff, 0xea, 0, 0x20, 0xea, 0, 0x30], true);
    rom.resize(512 * 1024, 0);
    rom[0x143] = 0xc0;
    rom[0x148] = 4;
    rom[31 * 0x4000] = 0x35;
    rom[512 * 1024 - 1] = 0x75;
    checksum(&mut rom);
    let mut m = Machine::load(rom.clone(), rgb_emulator::CGB_ENTRY).unwrap();
    run(&mut m, 3);
    assert_eq!((m.bank(), m.peek(0x4000), m.peek(0x7fff)), (31, 0x35, 0x75));
    for (code, bytes) in [(4, 128 * 1024), (2, 512 * 1024), (3, 256 * 1024)] {
        rom[0x148] = code;
        rom.resize(bytes, 0);
        checksum(&mut rom);
        assert_eq!(
            m.replace(rom.clone(), rgb_emulator::CGB_ENTRY),
            Err(LoadError::InvalidCapacity { code, bytes })
        );
        assert_eq!(m.peek(0x4000), 0x35);
    }
}

#[test]
fn audio_matches_across_split_io_speed_changes_and_reset() {
    use rgb_emulator::{AUDIO_HZ, CGB_ENTRY, FRAME_CYCLES};
    let mut rom = cartridge(
        &[
            0x3e, 0xf2, 0xe0, 0x12, 0xaf, 0xe0, 0x13, 0x3e, 0x87, 0xe0, 0x14, // pulse
            0x3e, 1, 0xe0, 0x4d, 0x10, 0, // switch to double speed
            0x3e, 0xa1, 0xe0, 0x21, 0x3e, 0x34, 0xe0, 0x22, 0x3e, 0x80, 0xe0, 0x23, // noise
            0x18, 0xfe,
        ],
        false,
    );
    rom[0x143] = 0xc0;
    checksum(&mut rom);
    let mut full = Machine::load(rom.clone(), CGB_ENTRY).unwrap();
    let mut split = Machine::load(rom, CGB_ENTRY).unwrap();
    let mut a = [0i16; 2048];
    let mut b = [0i16; 2048];
    let mut total = 0;
    for frame in 1..=5 {
        assert_eq!(full.advance(0, FRAME_CYCLES, || false), Ok(frame));
        while split.frames() < frame {
            let _ = split.advance(0, split.cycle_width(), || false);
            assert!(split.cycles() <= frame * FRAME_CYCLES);
        }
        let count = full.drain_audio(&mut a);
        assert_eq!(split.drain_audio(&mut b), count);
        assert_eq!(a[..count], b[..count]);
        assert!(a[..count].iter().any(|&v| v != 0));
        total += count as u64;
        assert_eq!(total / 2, full.cycles() * u64::from(AUDIO_HZ) / 4_194_304);
    }
    assert_eq!(full.advance(0, FRAME_CYCLES, || false), Ok(6));
    full.reset();
    assert_eq!(full.drain_audio(&mut a), 0);
    assert_eq!(full.peek(0xff26), 0xf1);
}
