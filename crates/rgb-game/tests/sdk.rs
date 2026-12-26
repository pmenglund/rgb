use rgb_game::{Animation, Button, Cell, Exit, Input, Map, Point, Scene, Screen, Sprite};
use rgb_hal::{FrameIo, VideoWrite};

static MAPS: [Map; 2] = [
    Map {
        tiles: &[0; 360],
        solid: [1, 7],
    },
    Map {
        tiles: &{
            let mut tiles = [0; 360];
            tiles[21] = 1;
            tiles[43] = 7;
            tiles
        },
        solid: [1, 7],
    },
];

#[test]
fn input_edges_and_opposites() {
    let mut keys = Input::default();
    keys.sample(0x11);
    assert!(keys.pressed(Button::A));
    assert_eq!(keys.direction(), (1, 0));
    keys.sample(0x13);
    assert!(keys.held(Button::A));
    assert!(!keys.pressed(Button::A));
    assert_eq!(keys.direction(), (0, 0));
    keys.sample(4);
    assert_eq!(keys.direction(), (0, -1));
    keys.sample(16);
    assert!(keys.pressed(Button::A));
}

#[test]
fn collision_tests_the_full_footprint_and_prevents_tunnelling() {
    let mut hero = Point { x: 0, y: 1 };
    assert!(!hero.move_by(&MAPS[1], 50, 0));
    assert!(!hero.move_by(&MAPS[1], -1, 0));
    assert!(hero.move_by(&MAPS[1], 0, 15));
    assert!(hero.move_by(&MAPS[1], 100, 0));
    assert_eq!(hero, Point { x: 16, y: 16 });
    assert_eq!(hero.cell(), Cell(2, 2));
    assert!(hero.overlaps(Point { x: 23, y: 23 }));
    assert!(!hero.overlaps(Point { x: 24, y: 16 }));
    assert!(!MAPS[0].fits(Point { x: 153, y: 136 }));
    assert!(MAPS[0].fits(Point { x: 152, y: 136 }));
    assert_eq!(MAPS[0].tile(Cell(20, 0)), None);
}

#[test]
fn invalid_exits_never_half_move_the_player() {
    let pos = Point::at(Cell(2, 3));
    let mut scene = Scene {
        room: 0,
        player: pos,
    };
    let door = Exit {
        at: Cell(2, 3),
        to: 1,
        spawn: Cell(4, 4),
    };
    for bad in [
        Exit {
            spawn: Cell(1, 1),
            ..door
        },
        Exit {
            spawn: Cell(20, 0),
            ..door
        },
        Exit { to: 2, ..door },
        Exit {
            at: Cell(1, 3),
            ..door
        },
    ] {
        assert!(!scene.enter(&MAPS, bad));
        assert_eq!((scene.room, scene.player), (0, pos));
    }
    assert!(scene.enter(&MAPS, door));
    assert_eq!((scene.room, scene.player), (1, Point::at(Cell(4, 4))));
}

#[derive(Default)]
struct Port {
    writes: Vec<(u16, u8)>,
    frames: usize,
}

impl FrameIo for Port {
    fn joypad(&self) -> u8 {
        16
    }
    fn end_frame(&mut self, writes: &[VideoWrite]) -> usize {
        self.frames += 1;
        let n = writes.len().min(2); // force partial VBlank acceptance
        self.writes
            .extend(writes[..n].iter().map(|w| (w.address.address(), w.value)));
        n
    }
}

#[test]
fn actor_animation_changes_only_dirty_oam_bytes_and_hides_on_request() {
    use std::{cell::RefCell, rc::Rc};
    struct Shared(Rc<RefCell<Port>>);
    impl FrameIo for Shared {
        fn joypad(&self) -> u8 {
            self.0.borrow().joypad()
        }
        fn end_frame(&mut self, writes: &[VideoWrite]) -> usize {
            self.0.borrow_mut().end_frame(writes)
        }
    }
    let port = Rc::new(RefCell::new(Port::default()));
    let mut screen = Screen::new(Shared(port.clone()), &[0; 64]);
    static LOADS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    use std::sync::atomic::Ordering;
    screen.on_room_load(|| {
        LOADS.fetch_add(1, Ordering::Relaxed);
    });
    screen.draw_room(&MAPS[0]);
    screen.draw_tile(Cell(19, 17), 1);
    assert!(screen.present());
    assert_eq!(LOADS.load(Ordering::Relaxed), 1);
    assert!(screen.input().pressed(Button::A));
    let mut actor = Sprite {
        pos: Point { x: 8, y: 13 },
        tile: 2,
        flip_x: true,
    };
    assert!(port
        .borrow()
        .writes
        .ends_with(&[(0x9a33, 1), (0xff40, 0x93)]));
    port.borrow_mut().writes.clear();
    screen.sprite(2, Some(actor));
    screen.present();
    assert_eq!(
        port.borrow().writes,
        [(0xfe08, 29), (0xfe09, 16), (0xfe0a, 2), (0xfe0b, 32)]
    );
    assert!(!screen.input().pressed(Button::A));
    port.borrow_mut().writes.clear();
    let walk = Animation {
        first: 2,
        frames: 2,
        ticks: 4,
    };
    assert_eq!(walk.tile(3), 2);
    assert_eq!(walk.tile(8), 2);
    actor.pos.x += 1;
    actor.tile = walk.tile(4);
    screen.sprite(2, Some(actor));
    screen.present();
    assert_eq!(port.borrow().writes, [(0xfe09, 17), (0xfe0a, 3)]);
    let frames = port.borrow().frames;
    screen.sprite(2, Some(actor));
    assert!(!screen.present());
    assert_eq!(port.borrow().frames, frames + 1);
    screen.sprite(2, None);
    screen.present();
    assert_eq!(port.borrow().writes.last(), Some(&(0xfe08, 0)));
}

#[test]
fn save_versions_wraparound_failed_writes_and_torn_records() {
    use rgb_game::Effect;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Memory {
        slots: [[u8; 10]; 2],
        available: bool,
        effect: (u16, u8),
    }

    struct Device<'a>(&'a RefCell<Memory>);
    impl FrameIo for Device<'_> {
        fn joypad(&self) -> u8 {
            0
        }
        fn end_frame(&mut self, writes: &[VideoWrite]) -> usize {
            writes.len()
        }
    }
    impl rgb_hal::GameIo for Device<'_> {
        fn pulse(&mut self, period: u16, envelope: u8) {
            self.0.borrow_mut().effect = (period, envelope);
        }
        fn read_slot(&mut self, second: bool) -> [u8; 10] {
            self.0.borrow().slots[second as usize]
        }
        fn write_slot(&mut self, second: bool, data: &[u8; 10]) -> bool {
            if !self.0.borrow().available {
                return false;
            }
            self.0.borrow_mut().slots[second as usize] = *data;
            true
        }
    }
    let memory = RefCell::new(Memory::default());
    let mut screen = Screen::new(Device(&memory), &[]);
    screen.play(Effect {
        period: 4096,
        volume: 17,
        decay: 0,
    });
    assert_eq!(memory.borrow().effect, (2047, 0xf1));
    let (mut file, empty) = screen.open_save(7);
    assert_eq!(empty, None);
    assert!(!screen.save(&mut file, [3; 6]));
    memory.borrow_mut().available = true;
    for count in 1..=256 {
        let payload = [count as u8; 6];
        assert!(screen.save(&mut file, payload));
        assert_eq!(screen.open_save(7).1, Some(payload));
    }
    assert_eq!(screen.open_save(8).1, None);
    memory.borrow_mut().slots[0][0] = 0;
    assert_eq!(screen.open_save(7).1, Some([255; 6]));
    let before = memory.borrow().slots;
    let (mut upgraded, payload) = screen.open_save_migrating(8, 7, |mut old| {
        old[0] = 42;
        Some(old)
    });
    assert_eq!(memory.borrow().slots, before);
    let payload = payload.unwrap();
    assert_eq!(payload[0], 42);
    memory.borrow_mut().available = false;
    assert!(!screen.save(&mut upgraded, payload));
    assert_eq!(screen.open_save(7).1, Some([255; 6]));
    memory.borrow_mut().available = true;
    assert!(screen.save(&mut upgraded, payload));
    assert_eq!(
        screen.open_save_migrating(8, 7, |_| panic!()).1,
        Some(payload)
    );
    assert_eq!(screen.open_save(7).1, Some([255; 6]));
    memory.borrow_mut().slots[1][4] ^= 1;
    assert_eq!(screen.open_save(7).1, None);
}
