// SPDX-License-Identifier: MIT
use rgb_game::{Camera, Cell, Map, Point, Screen, Sprite, World, WorldPoint};
use rgb_hal::{FrameIo, VideoWrite};
use std::cell::RefCell;

struct Display {
    vram: [u8; 1024],
    oam: [u8; 160],
    scroll: (u8, u8),
    enabled: bool,
    frames: usize,
    writes: usize,
    limit: usize,
}

impl Display {
    fn new() -> RefCell<Self> {
        RefCell::new(Self {
            vram: [0xff; 1024],
            oam: [0xff; 160],
            scroll: (0, 0),
            enabled: false,
            frames: 0,
            writes: 0,
            limit: 16,
        })
    }

    // Compare the complete visible tile rectangle with the unwrapped world.
    // Include the partially visible last column/row between tile boundaries.
    fn check(&self, p: WorldPoint, world: &World) {
        assert!(self.enabled);
        assert_eq!(self.scroll, (p.x as u8, p.y as u8));
        for y in p.y / 8..=(p.y + 143) / 8 {
            for x in p.x / 8..=(p.x + 159) / 8 {
                let slot = (y % 32) * 32 + x % 32;
                assert_eq!(
                    Some(self.vram[usize::from(slot)]),
                    world.tile(Cell(x as u8, y as u8)),
                    "world tile {x},{y} at {p:?}"
                );
            }
        }
    }
}

struct Port<'a>(&'a RefCell<Display>);

impl FrameIo for Port<'_> {
    fn joypad(&self) -> u8 {
        0
    }

    fn end_frame(&mut self, writes: &[VideoWrite]) -> usize {
        let mut d = self.0.borrow_mut();
        let n = writes.len().min(d.limit);
        d.frames += 1;
        d.writes = n;
        for w in &writes[..n] {
            let a = usize::from(w.address.address());
            match a {
                0x9800..=0x9bff => d.vram[a - 0x9800] = w.value,
                0xfe00..=0xfe9f => d.oam[a - 0xfe00] = w.value,
                0xff42 => d.scroll.1 = w.value,
                0xff43 => d.scroll.0 = w.value,
                0xff40 => d.enabled = w.value & 128 != 0,
                0xff47..=0xff49 => {}
                _ => panic!("unexpected address {a:04x}"),
            }
        }
        n
    }
}

fn at(x: u16, y: u16) -> WorldPoint {
    WorldPoint { x, y }
}

#[test]
fn stream_and_reverse_across_wrapped_rows_columns_and_corners() {
    for (w, h) in [
        (20, 18),
        (21, 32),
        (32, 32),
        (20, 51),
        (45, 18),
        (33, 33),
        (83, 75),
        (255, 255),
    ] {
        let tiles: Vec<_> = (0..usize::from(w) * usize::from(h))
            .map(|i| (i.wrapping_mul(37) ^ (i >> 3)) as u8)
            .collect();
        let world = World::new(&tiles, w, h, [1, 7]);
        let end = at(u16::from(w) * 8 - 160, u16::from(h) * 8 - 144);
        let display = Display::new();
        let mut screen = Screen::new(Port(&display), &[]);
        let mut camera = Camera::new(&mut screen, &world, at(389, 327));
        let mut pos = at(313.min(end.x), 259.min(end.y));
        assert_eq!(camera.origin(), pos);
        assert!(screen.present());
        display.borrow().check(pos, &world);
        // Reload immediately at the far corner and back. No intermediate
        // movement can repair a wrong initial cache or wrapped scroll value.
        let far = Camera::new(&mut screen, &world, at(u16::MAX, u16::MAX));
        assert!(screen.present());
        assert_eq!(far.origin(), end);
        display.borrow().check(end, &world);
        camera = Camera::new(&mut screen, &world, at(389, 327));
        assert!(screen.present());
        display.borrow().check(pos, &world);
        for goal in [
            at(0, 0),
            at(235, 251),
            at(187, 193),
            at(256, 259),
            at(255, 258),
            at(530, 0),
            at(0, 478),
            at(u16::MAX, u16::MAX),
            at(0, 0),
        ] {
            let dest = at(goal.x.min(end.x), goal.y.min(end.y));
            loop {
                let before = display.borrow().frames;
                let done = camera.pan_to(&mut screen, goal);
                assert!(!screen.present());
                pos.x = dest.x.clamp(pos.x.saturating_sub(1), pos.x + 1);
                pos.y = dest.y.clamp(pos.y.saturating_sub(1), pos.y + 1);
                assert_eq!(pos, camera.origin());
                assert_eq!(done, pos == dest);
                let d = display.borrow();
                assert_eq!(d.frames, before + 1);
                assert!(d.writes <= 10);
                d.check(pos, &world);
                if done {
                    break;
                }
            }
        }
    }
}

#[test]
fn follow_clips_sprites_keeps_hud_fixed_and_restores_room_origin() {
    let world = World::new(&[3; 64 * 64], 64, 64, [1, 7]);
    let d = Display::new();
    d.borrow_mut().limit = 2;
    let mut screen = Screen::new(Port(&d), &[]);
    let mut camera = Camera::new(&mut screen, &world, at(0, 0));
    assert_eq!(camera.origin(), at(0, 0));
    screen.sprite(
        1,
        Some(Sprite {
            pos: Point { x: 3, y: 5 },
            tile: 6,
            flip_x: false,
        }),
    );
    screen.present();
    for i in 0..=504 {
        let actor = at(i, i);
        camera.follow(&mut screen, actor);
        camera.sprite(&mut screen, 0, actor, 8, true);
        screen.present();
        let p = camera.origin();
        assert_eq!(
            p,
            at(i.saturating_sub(76).min(352), i.saturating_sub(68).min(368))
        );
        let bus = d.borrow();
        assert_eq!(
            &bus.oam[..4],
            &[(i - p.y + 16) as u8, (i - p.x + 8) as u8, 8, 32]
        );
        assert_eq!(&bus.oam[4..8], &[21, 11, 6, 0]);
        bus.check(p, &world);
    }
    let camera = Camera::new(&mut screen, &world, at(376, 368));
    assert_eq!(camera.origin(), at(300, 300));
    for (p, expected) in [
        (at(293, 293), [9, 1, 2, 0]),
        (at(459, 443), [159, 167, 2, 0]),
    ] {
        camera.sprite(&mut screen, 0, p, 2, false);
        screen.present();
        assert_eq!(&d.borrow().oam[..4], &expected);
    }
    for p in [
        at(292, 300),
        at(300, 292),
        at(460, 300),
        at(300, 444),
        at(44, 44),
    ] {
        camera.sprite(&mut screen, 0, at(300, 300), 2, false);
        camera.sprite(&mut screen, 0, p, 2, false);
        screen.present();
        assert_eq!(d.borrow().oam[0], 0);
    }
    screen.draw_room(&Map {
        tiles: &[4; 360],
        solid: [1, 7],
    });
    assert!(screen.present());
    assert_eq!(d.borrow().scroll, (0, 0));
}

#[test]
fn movement_uses_world_coordinates_and_the_entire_sprite() {
    let mut tiles = [0; 64 * 48];
    tiles[33 * 64 + 33] = 1;
    tiles[32 * 64 + 35] = 7;
    let world = World::new(&tiles, 64, 48, [1, 7]);
    let mut p = WorldPoint::at(Cell(32, 32));
    assert_eq!(p, at(256, 256));
    assert!(world.step(&mut p, 1, 1));
    assert_eq!(p, at(257, 256));
    assert!(!world.fits(at(257, 257)));
    assert!(!world.fits(at(273, 256)));
    assert!(world.fits(at(504, 376)));
    assert!(!world.step(&mut at(504, 376), 1, 1));
    assert!(!world.step(&mut at(0, 0), -1, -1));
    assert!(!world.fits(at(u16::MAX, u16::MAX)));
    assert_eq!(world.tile(Cell(64, 0)), None);
    assert_eq!(world.tile(Cell(0, 48)), None);
}

#[test]
#[should_panic]
fn reject_incomplete_row() {
    World::new(&[0; 359], 20, 18, [1, 7]);
}
