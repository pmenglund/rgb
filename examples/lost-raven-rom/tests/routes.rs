// Generate button-only routes from the same physics used by the cartridge.
// Each input is followed by the expected bytes of the published state.
#[path = "../src/game.rs"]
mod game;
#[path = "../src/world.rs"]
mod world;
use game::*;
use std::{env, fs, path::Path};

struct Route {
    g: Game,
    bytes: Vec<u8>,
}
impl Route {
    fn press(&mut self, pad: u8) {
        let g = &mut self.g;
        assert!(g.scroll() <= 96);
        g.tick(pad);
        self.bytes.extend_from_slice(&[
            pad,
            g.mode as u8,
            g.realm,
            g.room,
            g.x,
            g.y,
            g.hearts,
            g.lives,
            g.runes,
            g.checkpoint as u8,
            g.continued as u8,
            g.time,
            g.shield,
            g.magic,
            g.glide as u8,
            g.grounded as u8,
            g.lifted as u8,
            g.defeated as u8,
        ]);
    }
    fn hold(&mut self, pad: u8, n: usize) {
        for _ in 0..n {
            self.press(pad);
        }
    }
    fn tap(&mut self, pad: u8) {
        self.press(pad);
        self.press(0);
    }
    fn start() -> Self {
        let mut r = Self {
            g: Game::new(),
            bytes: vec![],
        };
        r.tap(START);
        r.hold(0, 30);
        r.tap(A);
        r.hold(0, 30);
        r.tap(START);
        r.hold(0, 16);
        r.tap(START);
        r.tap(B);
        r
    }

    // Try legal run-ups and jump timings. One step ends at a safe landing,
    // a door, or a goal. Never edit state in the route or the emulator.
    fn cross(&mut self, dir: u8, collect: bool) {
        let room = self.g.room;
        let want = if collect {
            self.g.local() | self.g.secret()
        } else {
            self.g.local()
        };
        for attempt in 0..40 {
            let mut best = None;
            let mut high = 0;
            let origin = self.g;
            let distance = |g: Game| if dir == RIGHT { g.x } else { 255 - g.x };
            for run in [0, 8, 16, 28, 42, 64] {
                for lift in [12, 22, 32, 48, 68, 170] {
                    for drop in [160, 104, 80, 60, 42, 25, 12] {
                        let mut g = origin;
                        let mut keys = Vec::new();
                        for t in 0..245 {
                            let jump = t - run;
                            let travel = if !collect && origin.x.abs_diff(116) < 20 && t < 6 {
                                0
                            } else if g.local() == want {
                                dir
                            } else if g.x == 116 {
                                0
                            } else if g.x < 116 {
                                RIGHT
                            } else {
                                LEFT
                            };
                            let key = travel
                                | if jump >= 0 && jump < drop && jump != lift {
                                    A
                                } else {
                                    0
                                }
                                | if t % 32 == 21 { B } else { 0 };
                            keys.push(key);
                            g.tick(key);
                            if g.lives != origin.lives
                                || g.hearts != origin.hearts
                                || (!collect && g.local() != want)
                            {
                                break;
                            }
                            let end = g.room != room || (dir == RIGHT && g.goal());
                            if end || (jump > 0 && g.grounded) {
                                let got = g.local() == want;
                                if !got
                                    && (end || distance(g) > 142 || g.y > 104 && distance(g) > 90)
                                {
                                    break;
                                }
                                let score = (if end { 2000 } else { distance(g) as i32 * 3 })
                                    + if got { 1000 } else { 0 };
                                if score > high
                                    && (end
                                        || distance(g) > distance(origin)
                                        || g.local() != origin.local())
                                {
                                    high = score;
                                    best = Some(keys);
                                }
                                break;
                            }
                        }
                    }
                }
            }
            let Some(keys) = best else {
                if attempt < 39 {
                    self.hold(0, 7);
                    continue;
                }
                panic!(
                    "no safe landing at {}:{} x{} y{} time{} dir{} runes{} want{}",
                    origin.realm,
                    room,
                    origin.x,
                    origin.y,
                    origin.time,
                    dir,
                    origin.local(),
                    want
                )
            };
            for k in keys {
                self.press(k);
            }
            if self.g.room != room || (dir == RIGHT && self.g.goal()) {
                return;
            }
            self.press(0);
        }
        panic!("route stalled");
    }
    fn realm(&mut self, all: bool, reverse: bool) {
        while !self.g.goal() {
            self.cross(RIGHT, all && !reverse);
        }
        if reverse {
            assert_eq!(self.g.parts(), 0);
            while self.g.room >= 3 {
                self.cross(LEFT, true);
            }
            assert_eq!(self.g.parts(), 2);
            while !self.g.goal() {
                self.cross(RIGHT, true);
            }
        }
        assert_eq!(self.g.parts(), if all { 2 } else { 0 });
        self.hold(0, 24);
        self.tap(UP);
        assert_eq!(self.g.mode, Mode::Victory);
        self.hold(0, 205);
        self.tap(A);
    }
    fn save(&self, out: &Path, name: &str) {
        println!("{name}: {} ticks", self.bytes.len() / 18);
        fs::write(out.join(format!("{name}.route")), &self.bytes).unwrap();
    }
}

fn lose_lives(route: &mut Route) {
    for _ in 0..2500 {
        route.press(RIGHT);
        if route.g.mode == Mode::Over {
            route.hold(0, 60);
            return;
        }
    }
    panic!("expected Game Over");
}

fn main() {
    let out = env::args().nth(1).unwrap();
    if out == "--inputs" {
        use std::io::{self, Read, Write};
        let mut inputs = Vec::new();
        io::stdin().take(90_001).read_to_end(&mut inputs).unwrap();
        assert!(!inputs.is_empty() && inputs.len() <= 90_000);
        let mut route = Route {
            g: Game::new(),
            bytes: Vec::new(),
        };
        for pad in inputs {
            route.press(pad);
        }
        io::stdout().write_all(&route.bytes).unwrap();
        return;
    }
    let mut retry = Route::start();
    retry.realm(true, false);
    while retry.g.room < 12 {
        retry.cross(RIGHT, true);
    }
    assert_eq!(retry.g.runes, 15);
    assert!(retry.g.checkpoint);
    lose_lives(&mut retry);
    assert_eq!(retry.g.runes, 15);
    retry.tap(A);
    assert_eq!(
        (
            retry.g.realm,
            retry.g.room,
            retry.g.hearts,
            retry.g.lives,
            retry.g.runes
        ),
        (1, 0, 3, 3, 3)
    );
    assert!(!retry.g.checkpoint && retry.g.continued);
    retry.hold(0, 220);
    lose_lives(&mut retry);
    retry.tap(A);
    assert_eq!(retry.g.mode, Mode::End);
    retry.hold(0, 45);
    retry.tap(START);
    assert_eq!(retry.g.mode, Mode::Title);
    retry.hold(0, 40);
    retry.save(Path::new(&out), "retry");
    for (name, all, reverse) in [
        ("bare", false, false),
        ("six", true, false),
        ("return", true, true),
    ] {
        let mut route = Route::start();
        for realm in 0..3 {
            assert_eq!(route.g.realm, realm);
            route.realm(all, reverse);
        }
        assert_eq!(route.g.mode, Mode::Credits);
        assert_eq!(route.g.runes, if all { 63 } else { 0 });
        route.hold(0, 60);
        route.save(Path::new(&out), name);
    }
}
