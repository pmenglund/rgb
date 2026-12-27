use rgb_game::rules::{Event::*, *};

#[test]
fn lighthouse_truth_table() {
    let locked = say(Page(4)).silent();
    let keeper = on(Interact)
        .when(all_on(Flags(3)))
        .then(grant(Flags(32)).say(Page(2)).silent())
        .otherwise(locked);
    let gate = all_on(Flags(35)).and(all_off(Flags(220)));
    let crown = on(Interact)
        .when(gate)
        .then(enter(Destination(9)).say(Page(0)).silent())
        .otherwise(locked);
    let mut successes = 0;
    for n in 0..=255 {
        let before = Flags(n);
        let granted = keeper.decide(Interact, before).unwrap();
        let eligible = n % 4 == 3;
        let expected = if eligible { n | 32 } else { n };
        assert_eq!(granted.page, Page(if eligible { 2 } else { 4 }));
        assert_eq!(granted.change.flags_after(before), Flags(expected));
        assert_eq!(granted.change.flags_after(Flags(expected)), Flags(expected));
        successes += usize::from(eligible);
        let crossed = crown.decide(Interact, before).unwrap();
        assert_eq!(gate.allows(before), n == 35);
        assert_eq!(
            crossed.change,
            if n == 35 {
                Change::Enter(Destination(9))
            } else {
                Change::Stay
            }
        );
        assert!(crossed.fits(10, 4));
        assert_eq!(crossed.fits(9, 4), n != 35);
    }
    assert_eq!(successes, 64);
}

#[test]
fn invalid_rules_have_no_partial_effects() {
    let branch = grant(Flags(8)).say(Page(2)).silent();
    let impossible = on(Interact)
        .when(all_on(Flags(1)).and(all_off(Flags(1))))
        .then(branch)
        .otherwise(branch);
    assert!(!impossible.is_valid());
    assert!(impossible.decide(Interact, Flags(1)).is_none());
    let always = on(Interact)
        .when(all_on(Flags(0)))
        .then(branch)
        .otherwise(say(Page(0)).silent());
    assert!(always.is_valid());
    assert!(always.decide(Defeated, Flags(0)).is_none());
    for _ in 0..2 {
        let result = always.decide(Interact, Flags(0)).unwrap();
        assert_eq!(result.page, Page(2));
        assert!(!result.fits(1, 1));
        assert!(result.fits(1, 2));
    }
    assert_eq!(toggle(Flags(6)).flags_after(Flags(3)), Flags(5));
}
