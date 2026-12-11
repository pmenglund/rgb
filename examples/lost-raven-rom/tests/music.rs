//! Run directly with rustc --test so these tests use the host's standard
//! library without linking the cartridge startup code.
#[path = "../src/music.rs"]
mod music;
use music::Music;
use std::cell::RefCell;

type Writes = Vec<(u16, u8)>;
thread_local! {
    static WRITES: RefCell<Writes> = const { RefCell::new(Vec::new()) };
}

fn put(address: u16, value: u8) {
    assert!((0xff10..=0xff26).contains(&address) || (0xff30..=0xff3f).contains(&address));
    WRITES.with(|writes| writes.borrow_mut().push((address, value)));
}

fn drain() -> Writes {
    WRITES.with(RefCell::take)
}

fn play(music: &mut Music, ticks: usize) -> Writes {
    for _ in 0..ticks {
        music.tick();
    }
    drain()
}

fn triggered(writes: &[(u16, u8)], register: u16) -> bool {
    writes.iter().any(|&(a, v)| a == register && v & 0x80 != 0)
}

fn lead_notes(writes: &[(u16, u8)]) -> Vec<u16> {
    writes
        .windows(2)
        .filter(|pair| pair[0].0 == 0xff13 && pair[1].0 == 0xff14)
        .map(|pair| u16::from(pair[0].1) | (u16::from(pair[1].1 & 7) << 8))
        .collect()
}

#[test]
fn opening_and_loop_preserve_the_call_in_each_tempo() {
    let mut music = Music::new();
    for (realm, tempo) in [12, 16, 10, 15].into_iter().enumerate() {
        music.start(realm as u8);
        let setup = drain();
        assert_eq!(&setup[..2], &[(0xff26, 0), (0xff26, 0x80)]);
        assert_eq!(setup.iter().filter(|(a, _)| *a >= 0xff30).count(), 16);
        let first = play(&mut music, 8 * tempo);
        assert_eq!(lead_notes(&first), [1825, 1899, 1881]);
        assert!(triggered(&first, 0xff1e));
        assert!(!triggered(&first, 0xff19));
        assert!(!triggered(&first, 0xff23));
        play(&mut music, 15 * 8 * tempo);
        assert_eq!(play(&mut music, 8 * tempo), first);
    }
}

#[test]
fn pickups_chime_now_and_add_each_part_only_on_a_downbeat() {
    let mut music = Music::new();
    for (realm, tempo) in [12, 16, 10].into_iter().enumerate() {
        let bar = 8 * tempo;
        music.start(realm as u8);
        play(&mut music, 1);
        music.pickup(1);
        assert!(triggered(&drain(), 0xff19));
        assert!(!triggered(&play(&mut music, bar - 1), 0xff23));
        assert!(triggered(&play(&mut music, 1), 0xff23));
        music.pickup(2);
        assert!(triggered(&drain(), 0xff19));
        play(&mut music, 13);
        assert!(!triggered(&play(&mut music, bar - 14), 0xff19));
        let full = play(&mut music, bar);
        assert!(triggered(&full, 0xff23));
        assert!(triggered(&full, 0xff19));
        music.start(realm as u8);
        let after_continue = play(&mut music, 2 * bar);
        assert!(!triggered(&after_continue, 0xff23));
        assert!(!triggered(&after_continue, 0xff19));
    }
}

#[test]
fn pause_mutes_and_freezes_the_sequence_including_pickups() {
    let mut music = Music::new();
    music.start(0);
    play(&mut music, 1);
    music.pickup(1);
    play(&mut music, 3);
    music.pause(true);
    assert_eq!(play(&mut music, 200), [(0xff25, 0)]);
    music.pause(false);
    let resume = play(&mut music, 1);
    assert_eq!(resume[0], (0xff25, 0xff));
    assert!(triggered(&resume, 0xff19));
    assert!(!triggered(&play(&mut music, 91), 0xff23));
    assert!(triggered(&play(&mut music, 1), 0xff23));
}

#[test]
fn damage_takes_priority_over_casts_without_delaying_the_lead() {
    let mut music = Music::new();
    music.start(0);
    drain();
    music.cast();
    assert!(triggered(&drain(), 0xff23));
    music.hurt();
    assert!(triggered(&drain(), 0xff23));
    music.cast();
    assert!(drain().is_empty());
    assert_eq!(lead_notes(&play(&mut music, 18)), [1825]);
    music.cast();
    assert!(triggered(&drain(), 0xff23));
}

#[test]
fn the_reunion_always_answers_and_every_cue_stops() {
    let mut music = Music::new();
    for realm in 0..4 {
        for runes in 0..=2 {
            music.start(2);
            if runes != 0 {
                music.pickup(runes);
            }
            play(&mut music, 88);
            if realm == 3 {
                music.game_over();
            } else {
                music.finish(realm);
            }
            let notes = lead_notes(&play(&mut music, 192));
            assert_eq!(notes == [1825, 1899, 1881, 1849, 1860, 1825], realm == 2);
            assert!(!notes.is_empty());
            assert!(play(&mut music, 300).is_empty());
        }
    }
}
