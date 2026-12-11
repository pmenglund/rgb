use rgb_emulator::{Machine, StopReason, DMG_ENTRY, FRAME_CYCLES};

fn program(code: &[u8]) -> Machine {
    let mut rom = vec![0; 32768];
    rom[0x100..0x100 + code.len()].copy_from_slice(code);
    rom[0x14d] = 0xe7;
    Machine::load(rom, DMG_ENTRY).unwrap()
}

#[test]
fn access_follows_the_lcd_modes_even_when_peeking_is_unrestricted() {
    let mut m = program(&[0x3e, 0x55, 0xea, 0x9f, 0xfe, 0xfa, 0x9f, 0xfe]);
    assert_eq!(m.peek(0xff41) & 3, 2);
    for _ in 0..3 {
        m.step().unwrap();
    }
    assert_eq!((m.peek(0xfe9f), m.registers().a), (0, 0xff));
    let mut m = program(&[0x18, 0xfe]);
    for (delta, mode, ly) in [
        (80, 3, 0),
        (172, 0, 0),
        (204, 2, 1),
        (456 * 143, 1, 144),
        (456 * 9, 1, 153),
        (4, 1, 0),
    ] {
        let err = m.advance(0, delta, || false).unwrap_err();
        assert_eq!(err.elapsed, delta);
        assert_eq!((m.peek(0xff41) & 3, m.peek(0xff44)), (mode, ly));
    }
    assert_eq!(m.advance(0, 452, || false), Ok(1));
    assert_eq!(m.cycles(), FRAME_CYCLES);
    assert_eq!(m.peek(0xff41) & 3, 2);
}

#[test]
fn disabled_lcd_times_out_then_joypad_allows_recovery() {
    // Turn off LCD, poll Right, then enable the LCD and loop.
    let mut m = program(&[
        0xaf, 0xe0, 0x40, 0xf0, 0, 0xe6, 1, 0x20, 0xfa, 0x3e, 0x91, 0xe0, 0x40, 0x18, 0xfe,
    ]);
    let timeout = m.advance(0, FRAME_CYCLES * 2 + 3, || false).unwrap_err();
    assert_eq!(timeout.reason, StopReason::NoCompletedFrame);
    assert_eq!(
        (timeout.elapsed, timeout.last_frame),
        (FRAME_CYCLES * 2, None)
    );
    assert!(!m.display_enabled());
    assert!(m.pixels().is_none());
    assert_eq!(m.peek(0xff44), 0);
    assert_eq!(m.advance(1, 2 * FRAME_CYCLES, || false), Ok(1));
    assert!(m.display_enabled());
    assert_eq!(m.pixels().unwrap().len(), 69120);
    assert_eq!(m.advance(0, FRAME_CYCLES, || false), Ok(2));
}

#[test]
fn cancel_before_and_during_execution_then_resume() {
    let mut m = program(&[0x18, 0xfe]);
    let error = m.advance(1, 100, || true).unwrap_err();
    assert_eq!(error.reason, StopReason::Cancelled);
    assert_eq!((error.elapsed, m.buttons()), (0, 0));
    let mut calls = 0;
    let error = m
        .advance(1, FRAME_CYCLES, || {
            calls += 1;
            calls == 4
        })
        .unwrap_err();
    assert_eq!(error.reason, StopReason::Cancelled);
    assert_eq!((error.elapsed, error.cycle, m.buttons()), (36, 36, 1));
    assert_eq!(m.advance(0, FRAME_CYCLES - 36, || false), Ok(1));
    assert_eq!(m.cycles(), FRAME_CYCLES);
}

#[test]
fn one_machine_cycle_steps_match_full_speed_including_split_writes_and_interrupts() {
    let code = [
        0x3e, 4, 0xea, 0xff, 0xff, 0xe0, 0x0f, 0xfb, 0, 0x08, 0, 0xc0, 0x21, 0, 0xc0, 0xcb, 0x06,
        0x34, 0x18, 0xfb,
    ];
    let mut rom = vec![0; 32768];
    rom[0x100..0x100 + code.len()].copy_from_slice(&code);
    rom[0x14d] = 0xe7;
    rom[0x50] = 0xd9;
    let mut fast = Machine::load(rom.clone(), DMG_ENTRY).unwrap();
    let mut split = Machine::load(rom, DMG_ENTRY).unwrap();
    for frame in 1..=2 {
        assert_eq!(fast.advance(0, FRAME_CYCLES, || false), Ok(frame));
        for _ in 1..FRAME_CYCLES / 4 {
            let outcome = split.advance(0, 4, || false).unwrap_err();
            assert_eq!(outcome.elapsed, 4);
        }
        assert_eq!(split.advance(0, 4, || false), Ok(frame));
        assert_eq!(fast.registers(), split.registers());
        assert_eq!(fast.cycles(), split.cycles());
        for addr in 0..=u16::MAX {
            assert_eq!(fast.peek(addr), split.peek(addr), "address {addr:04x}");
        }
    }
}

#[test]
fn halted_cpu_resumes_a_split_interrupt_after_the_request_is_cleared() {
    // Clear IF, enable VBlank, then EI, NOP, HALT.
    let mut m = program(&[0xaf, 0xe0, 0x0f, 0x3e, 1, 0xea, 0xff, 0xff, 0xfb, 0, 0x76]);
    let mut polls = 0;
    let cancelled = m
        .advance(0, FRAME_CYCLES, || {
            polls += 1;
            polls == 11
        })
        .unwrap_err();
    assert_eq!(cancelled.reason, StopReason::Cancelled);
    assert_eq!(cancelled.elapsed, 64);
    assert_eq!(m.registers().pc, 0x10b);
    let until_irq = 144 * 456 - m.cycles();
    assert_eq!(
        m.advance(0, until_irq, || false).unwrap_err().elapsed,
        until_irq
    );
    assert_eq!(m.peek(0xff0f) & 1, 1);
    for cycle in 1..=5 {
        assert_eq!(m.advance(0, 4, || false).unwrap_err().elapsed, 4);
        assert_eq!(m.peek(0xff0f) & 1, 0);
        assert_eq!(m.vblank_interrupts(), 1);
        assert_eq!(m.registers().pc, if cycle == 5 { 0x40 } else { 0x10b });
    }
}

#[test]
fn vblank_writes_change_the_map_before_the_completed_picture() {
    // Tile 1 has one black pixel. Switch the first tile during VBlank.
    let mut m = program(&[
        0xaf, 0xe0, 0x40, 0x3e, 0x80, 0xea, 0x10, 0x80, 0xea, 0x11, 0x80, 0x3e, 0xe4, 0xe0, 0x47,
        0x3e, 0x91, 0xe0, 0x40, 0xf0, 0x44, 0xfe, 144, 0x38, 0xfa, 0x3e, 1, 0xea, 0, 0x98, 0x18,
        0xfe,
    ]);
    assert_eq!(m.advance(0, 2 * FRAME_CYCLES, || false), Ok(1));
    assert_eq!(m.peek(0x9800), 1);
    assert_eq!(&m.pixels().unwrap()[..6], &[255; 6]);
    assert_eq!(m.advance(0, FRAME_CYCLES, || false), Ok(2));
    assert_eq!(&m.pixels().unwrap()[..6], &[0, 0, 0, 255, 255, 255]);
}

#[test]
fn fault_reports_the_last_published_picture() {
    let mut m = program(&[0xf0, 0, 0xe6, 1, 0x20, 0xfa, 0xd3]);
    assert_eq!(m.advance(0, FRAME_CYCLES, || false), Ok(1));
    let error = m.advance(1, FRAME_CYCLES, || false).unwrap_err();
    let StopReason::Fault(fault) = error.reason else {
        panic!("expected a fault")
    };
    assert_eq!(
        (fault.last_frame, fault.pc, fault.opcode),
        (Some(1), 0x106, 0xd3)
    );
    assert_eq!(m.last_frame(), Some(1));
}

#[test]
fn stop_reports_the_exact_clock_and_waits_for_a_button() {
    let mut m = program(&[0x10, 0, 0x18, 0xfe]);
    for elapsed in [4, 0] {
        let err = m.advance(0, FRAME_CYCLES, || false).unwrap_err();
        assert_eq!(err.reason, StopReason::Stopped);
        assert_eq!((err.cycle, err.elapsed, err.last_frame), (4, elapsed, None));
        assert_eq!(m.registers().pc, 0x102);
    }
    assert_eq!(m.advance(1, FRAME_CYCLES, || false), Ok(1));
}

#[test]
fn each_opcode_can_resume_at_every_machine_cycle() {
    for prefix in [false, true] {
        for op in 0..=255 {
            let code = if prefix { [0xcb, op, 0] } else { [op, 0, 0xc0] };
            let mut full = program(&code);
            if full.step().is_err() {
                continue;
            }
            for split in (4..full.cycles()).step_by(4) {
                let mut paused = program(&code);
                let before = paused.registers();
                let err = paused.advance(0, split, || false).unwrap_err();
                assert_eq!(err.reason, StopReason::NoCompletedFrame);
                assert_eq!(err.elapsed, split);
                assert_eq!(paused.registers(), before);
                paused.step().unwrap();
                assert_eq!(paused.cycles(), full.cycles(), "{code:x?}");
                assert_eq!(paused.registers(), full.registers(), "{code:x?}");
                for addr in [0xc000, 0xc001, 0xff00, 0xff04, 0xff0f, 0xfffc, 0xfffd] {
                    assert_eq!(paused.peek(addr), full.peek(addr), "{code:x?} {addr:x}");
                }
            }
        }
    }
}

#[test]
fn watch_canonicalizes_echo_writes_and_does_not_replay_split_stores() {
    let mut m = program(&[0x08, 0, 0xe0, 0x18, 0xfe]);
    assert!(!m.watch_wram(0xbfff, 2));
    assert!(!m.watch_wram(0xcfff, 2));
    assert!(!m.watch_wram(0xffff, 2));
    assert!(m.watch_wram(0xc000, 2));
    assert_eq!(m.advance(0, 16, || false).unwrap_err().elapsed, 16);
    assert_eq!(m.advance(0, FRAME_CYCLES, || false), Ok(1));
    let writes = m.take_writes();
    assert!(!writes.overflow);
    assert_eq!(writes.events.len(), 2);
    for (n, w) in writes.events.iter().enumerate() {
        assert_eq!(w.frame, 1);
        assert_eq!(w.address, 0xc000 + n as u16);
        assert_eq!(w.cycle, 16 + 4 * n as u64);
        assert_eq!(w.value, m.peek(w.address));
    }
    assert!(m.take_writes().events.is_empty());
}

#[test]
fn watch_is_bounded_even_when_the_lcd_never_completes_a_frame() {
    let mut m = program(&[0xaf, 0xe0, 0x40, 0xea, 0, 0xc0, 0x18, 0xfb]);
    assert!(m.watch_wram(0xc000, 1));
    assert_eq!(
        m.advance(0, FRAME_CYCLES, || false).unwrap_err().reason,
        StopReason::NoCompletedFrame
    );
    let writes = m.take_writes();
    assert!(writes.overflow);
    assert_eq!(writes.events.len(), 1024);
    assert!(writes.events.windows(2).all(|w| w[0].cycle < w[1].cycle));
    let cleared = m.take_writes();
    assert!(!cleared.overflow && cleared.events.is_empty());
}
