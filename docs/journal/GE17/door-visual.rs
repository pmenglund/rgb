// SPDX-License-Identifier: MIT
// Append to a private copy of the generated host/quest.rs for the Dock task.
// Capture the actual last map write to the lift before pressing A.
#[test]
fn dock_drawing_and_activation_agree() {
    struct Display(Counter<u8>);
    impl FrameIo for &Display {
        fn joypad(&self) -> u8 {
            0
        }
        fn end_frame(&mut self, writes: &[VideoWrite]) -> usize {
            for w in writes {
                if w.address.address() == 0x9800 + 9 * 32 + 17 {
                    self.0.set(w.value);
                }
            }
            writes.len()
        }
    }

    let mut world = world();
    let door = 3 + 2 + 4 * 10;
    assert_eq!(&world.data[door..door + 6], &[1, 17, 9, 8, 3, 252]);
    let mut differences = Vec::new();
    for (need, forbidden) in [(3, 252), (0, 0)] {
        world.data[door + 4] = need;
        world.data[door + 5] = forbidden;
        for power in 0..=u8::MAX {
            let saved = [0, 17, 9, power, power, 0];
            let mut game = Room::new(&world);
            game.restore(saved);
            let display = Display(Counter::new(255));
            let mut screen = Screen::new(&display, &[]);
            game.draw(&mut screen);
            screen.present();
            let tile = display.0.get();
            assert!(matches!(tile, 8 | 9));
            let entered = run(&world, &Port::default(), saved, &[A]).0 == 1;
            let expected = power & need == need && power & forbidden == 0 && power & 9 == 1;
            assert_eq!(entered, expected, "power {power}");
            if (tile == 9) != entered {
                differences.push((need, forbidden, power, tile, entered));
            }
        }
        eprintln!(
            "mask {need}/{forbidden}: {} differences",
            differences.iter().filter(|t| t.0 == need).count()
        );
    }
    assert!(
        differences.is_empty(),
        "first (need, forbidden, power, tile, entered) = {:?}",
        differences[0]
    );
}
