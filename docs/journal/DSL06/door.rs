#[test]
fn dock_requires_both_the_studio_masks_and_the_extra_lamps() {
    let mut world = world();
    let check = |world: &World, id, power, expected_room, expected_page, tone| {
        let port = Port::default();
        let state = run(world, &port, [id, 17, 9, power, power, 0], &[A, A]);
        assert_eq!(
            (state.0, state.1, state.2),
            (expected_room, power, expected_page)
        );
        assert_eq!(*port.sounds.borrow(), [(1, tone, 0xa2)]);
    };
    // Keep both original required and forbidden flags in the predicate.
    check(&world, 0, 1, 0, 5, 900);
    check(&world, 0, 7, 0, 5, 900);
    check(&world, 0, 3, 1, 0, 1790);
    // The same door and map in another room retain the normal locked tone.
    world.data[3 + 11] = 42;
    check(&world, 42, 0, 42, 5, 950);
    world.data[3 + 11] = 0;
    // Neutralize only the Dock door's data requirements, in memory.
    let door = 3 + 2 + 4 * 10;
    assert_eq!(&world.data[door..door + 6], &[1, 17, 9, 8, 3, 252]);
    world.data[door + 4..door + 6].fill(0);
    for power in [0, 8, 9] {
        check(&world, 0, power, 0, 5, 900);
    }
    check(&world, 0, 1, 1, 0, 1790);
    world.data[3 + 11] = 42;
    check(&world, 42, 0, 1, 0, 1790);
}
