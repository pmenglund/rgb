#[path = "../src/game.rs"]
mod game;
#[path = "../src/world.rs"]
mod world;
use game::*;

fn play() -> Game {
    let mut g = Game::new();
    for button in [START, 0, A, 0] {
        g.tick(button);
    }
    assert_eq!(g.mode, Mode::Play);
    g
}

#[test]
fn glide_cast_preserves_landing_and_all_runes() {
    let mut a = play();
    a.runes = 3;
    for i in 0..36 {
        a.tick(if i == 12 { RIGHT } else { RIGHT | A });
    }
    assert!(a.lifted && a.glide);
    let mut b = a;
    for i in 0..110 {
        a.tick(A);
        b.tick(A | if i == 0 { B } else { 0 });
        assert_eq!((a.x, a.y, a.vy, a.grounded), (b.x, b.y, b.vy, b.grounded));
        if i == 0 {
            assert!(b.magic > 0);
        }
        assert_eq!(b.runes, 3);
    }
    assert!(!b.lifted);
}

#[test]
fn no_third_jump_and_landing_recharges() {
    let mut g = play();
    for k in [A, 0, A, 0] {
        g.tick(k);
    }
    let v = g.vy;
    g.tick(A);
    assert!(g.vy > v);
    for _ in 0..60 {
        g.tick(0);
    }
    assert!(g.grounded && !g.lifted);
    g.tick(A);
    assert!(g.vy < 0);
}

fn fall(g: &mut Game) {
    g.y = 151;
    g.grounded = false;
    g.vy = 15;
    g.tick(0);
}

#[test]
fn rescue_checkpoint_and_single_continue() {
    let mut g = play();
    g.realm = 1;
    g.runes = 7;
    fall(&mut g);
    assert_eq!((g.hearts, g.y, g.lives), (2, 104, 3));
    fall(&mut g);
    fall(&mut g);
    assert_eq!((g.room, g.hearts, g.lives, g.runes), (0, 3, 2, 7));
    g.room = 8;
    g.x = 44;
    g.tick(0);
    assert!(g.checkpoint);
    g.room = 3;
    g.runes = 15;
    for _ in 0..3 {
        fall(&mut g);
    }
    assert_eq!((g.room, g.lives, g.runes), (8, 1, 15));
    for _ in 0..3 {
        fall(&mut g);
    }
    assert_eq!(g.mode, Mode::Over);
    let mut decline = g;
    decline.tick(B);
    assert_eq!(decline.mode, Mode::End);
    g.tick(A);
    assert!(g.continued && !g.checkpoint);
    assert_eq!(
        (g.room, g.realm, g.lives, g.hearts, g.runes),
        (0, 1, 3, 3, 3)
    );
    for _ in 0..9 {
        fall(&mut g);
    }
    assert_eq!(g.mode, Mode::Over);
    g.tick(A);
    assert_eq!(g.mode, Mode::End);
    g.tick(0);
    g.tick(START);
    assert!(!g.continued && !g.checkpoint);
    assert_eq!((g.mode, g.realm, g.runes), (Mode::Title, 0, 0));
}

#[test]
fn either_pickup_order_is_idempotent() {
    for r in 0..3 {
        for order in [[3, 11], [11, 3]] {
            let mut g = play();
            g.realm = r;
            for (i, room) in order.into_iter().enumerate() {
                g.room = room;
                g.x = 116;
                g.y = g.rune_y();
                for _ in 0..3 {
                    g.tick(0);
                }
                assert_eq!(g.parts(), 1 + i as u8);
            }
        }
    }
}

#[test]
fn grounded_magic_hits_small_foes_and_giants_ignore_it() {
    let mut g = play();
    g.room = 2;
    g.x = 80;
    g.y = 80;
    g.tick(B | RIGHT);
    for _ in 0..8 {
        g.tick(0);
    }
    assert!(g.defeated);
    g.room = 5;
    g.defeated = false;
    g.magic = 0;
    g.x = 87;
    g.y = 96;
    g.tick(B);
    for _ in 0..8 {
        g.tick(0);
    }
    assert!(!g.defeated);
}

#[test]
fn damage_has_grace_and_pause_freezes_time() {
    let mut g = play();
    g.room = 2;
    g.x = 95;
    g.y = 70;
    g.tick(0);
    g.tick(0);
    assert_eq!(g.hearts, 2);
    let t = g.time;
    g.tick(START);
    for _ in 0..100 {
        g.tick(LEFT | A);
    }
    assert_eq!((g.mode, g.time, g.x), (Mode::Pause, t, 95));
    g.tick(START);
    assert_eq!(g.mode, Mode::Play);
    assert!(g.shield > 0);
    assert_eq!(g.scroll(), 15);
}
