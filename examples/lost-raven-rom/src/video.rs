use super::{put, read, SHADOW, STATE};
use crate::game::{Game, Mode, LEFT, RIGHT};
use crate::world::{LAST, STONE};

const CREST: u16 = STATE + 0x20;
const PROMPT: u16 = STATE + 0x100;

fn vblank() {
    while read(0xff44) >= 144 {}
    while read(0xff44) < 144 {}
}

pub fn setup() {
    // DMA runs in high RAM so it cannot fetch from a busy bus. The delay
    // loop covers 160 M-cycles before the return touches the WRAM stack.
    let code = [
        0x3e,
        (SHADOW >> 8) as u8,
        0xe0,
        0x46,
        0x3e,
        0x2a,
        0x3d,
        0x20,
        0xfd,
        0xc9,
    ];
    for (i, b) in code.iter().enumerate() {
        put(0xff80 + i as u16, *b);
    }
    for i in 0..160 {
        put(SHADOW + i, 0);
    }
}

// All sources and destinations start on a 256-byte boundary.
#[inline(always)]
fn copy(source: u8, dest: u8, blocks: u8) {
    put(0xff51, source);
    put(0xff52, 0);
    put(0xff53, dest);
    put(0xff54, 0);
    put(0xff55, blocks - 1);
}

// Keep the whole bank-switch window in ROM0 alongside the reset stub.
// No interrupt, out-of-line call or access to a static during this interval.
#[inline(never)]
#[link_section = ".text.rrt0"]
#[no_mangle]
fn transfer(scene: u8) {
    let base = if scene & 1 == 0 { 0x40u8 } else { 0x60 };
    put(0x2000, 2 + (scene >> 1));
    put(0xff4f, 0);
    copy(base, 0, 128);
    copy(base + 8, 8, 128);
    copy(base + 16, 0x18, 36);
    put(0xff4f, 1);
    copy(base + 20, 0x18, 36);
    put(0xff68, 0x80);
    let addr = (base as u16 + 24) << 8;
    for i in 0..64 {
        put(0xff69, read(addr + i));
    }
    if scene == 48 {
        copy(0x59, 0, 70);
        put(0xff6a, 0x80);
        for i in 0..64 {
            put(0xff6b, read(0x5840 + i));
        }
    }
    put(0xff4f, 0);
    put(0x2000, 1);
}

pub fn load(g: &Game, #[cfg(feature = "multicart")] arcade: &mut rgb_arcade::Arcade) {
    use Mode::*;
    let id = match g.mode {
        Play => g.scene(),
        Title => 48,
        Quest => 49,
        Victory => 50 + g.realm,
        Over if !g.continued => 53,
        Over => 54,
        End => 55,
        Credits => 56,
        Pause => 57 + g.realm,
    };
    #[cfg(feature = "multicart")]
    if read(0xff40) & 128 == 0 && g.mode != Title {
        // A resume skips the title. Load its atlas and object palettes
        // before enabling the LCD for the first playable picture.
        transfer(48);
    }
    if read(0xff40) & 128 != 0 {
        vblank();
    }
    put(0xff40, 0);
    // Scene changes already require a blank LCD. Finish any checkpoint
    // here so the last visible frame never waits on a RAM transaction.
    #[cfg(feature = "multicart")]
    if !matches!(g.mode, Title | Quest | Pause) {
        arcade.store(g.progress());
    }
    transfer(id);
    // Preserve the local highlight color for the fjord, ice and clouds.
    put(0xff68, 30);
    put(CREST, read(0xff69));
    if g.mode == Victory {
        // Uncover the prompt when the last note has finished.
        for i in 0..20 {
            put(PROMPT + i, read(0x99e0 + i));
            put(0x99e0 + i, 244);
        }
    }
    put(0xff42, 0);
    put(0xff43, if g.mode == Play { g.scroll() } else { 0 });
    for i in 0..40 {
        put(0xfe00 + 4 * i, 0);
    }
    put(0xff40, 0x97);
}

pub fn present(g: &Game, #[cfg(feature = "multicart")] capture: rgb_arcade::Pending) {
    let scroll = if g.mode == Mode::Play { g.scroll() } else { 0 };
    vblank();
    #[cfg(feature = "multicart")]
    capture.commit();
    put(0xff43, scroll);
    if g.mode == Mode::Play && g.time & 7 == 0 {
        let crest = read(CREST);
        let phase = (g.time >> 3) & 7;
        let fade = if phase < 4 { phase } else { 7 - phase };
        put(0xff68, 30);
        put(
            0xff69,
            (crest & 0xe0) | ((crest & 31).saturating_sub(fade * 2)),
        );
    }
    if g.mode == Mode::Victory && g.time == 192 {
        for i in 0..20 {
            put(0x99e0 + i, read(PROMPT + i));
        }
    }
    // SAFETY: setup installed the fixed delay routine. No interrupts run.
    unsafe {
        core::arch::asm!("call 0xff80",out("a") _);
    }
    // Poll once early in the visible frame, after both emulators have
    // latched the next buttons. The OAM transfer belongs to the prior frame.
    while read(0xff44) >= 144 {}
    while read(0xff44) < 2 {}
}

struct Layer {
    next: u16,
    scroll: u8,
}
impl Layer {
    fn single(&mut self, x: u8, y: u8, tile: u8, attr: u8) {
        put(self.next, y + 16);
        put(self.next + 1, x);
        put(self.next + 2, tile);
        put(self.next + 3, attr | 8);
        self.next += 4;
    }
    // Object centers in world pixels. Cull before the wrapping OAM offset.
    fn pair(&mut self, x: u8, y: u8, tile: u8, attr: u8) {
        if x < self.scroll || x - self.scroll >= 168 {
            return;
        }
        let sx = x - self.scroll;
        let flip = (attr & 32) >> 4;
        self.single(sx, y, tile + flip, attr);
        self.single(sx + 8, y, tile + 2 - flip, attr);
    }
    fn hud(&mut self, g: &Game) {
        for i in 0..3 {
            self.single(12 + i * 10, 3, if i < g.hearts { 56 } else { 58 }, 7);
            if i < g.lives {
                self.single(49 + i * 9, 3, 64, 0);
            }
        }
        for i in 0..2 {
            self.single(
                145 + i * 10,
                3,
                if g.local() & (1 << i) != 0 { 60 } else { 62 },
                4,
            );
        }
    }
    fn play(&mut self, g: &Game, keys: u8) {
        let flip = if g.left { 32 } else { 0 };
        let wing = (g.time >> 1) & 4;
        let stride = if keys & (LEFT | RIGHT) == 0 { 0 } else { wing };
        let pose = if g.grounded {
            stride
        } else if g.glide {
            12
        } else {
            8
        };
        if g.shield & 4 == 0 {
            self.pair(g.x, g.y - 16, pose, flip);
        }
        let bird = if g.glide {
            g.x
        } else if g.left {
            g.x.saturating_add(13)
        } else {
            g.x.saturating_sub(13).max(8)
        };
        self.pair(bird, g.y.saturating_sub(30), 16 + wing, 1 | flip);
        if g.magic > 7 {
            self.pair(g.bolt_x, g.bolt_y - 8, 36, 2 | (g.magic & 1) << 5);
        }
        if g.enemy() {
            let (x, y) = g.foe();
            let turn = if g.time & 64 == 0 { 0 } else { 32 };
            if g.giant() {
                self.pair(x, y - 8, 28, 3 | turn);
            } else {
                self.pair(x, y - 8, 24, 2 | turn);
            }
        }
        if g.secret() & !g.local() != 0 {
            self.pair(116, g.rune_y() - 18 + (g.time >> 3 & 3), 32, 4);
        }
        if g.room == STONE && g.checkpoint {
            self.pair(44, 84, 44, 6);
        }
        if g.room == LAST {
            if g.realm == 1 {
                self.pair(212, 61, 52, 5);
            }
            if g.realm == 2 {
                self.pair(215, 62, 40, 5 | 32);
            }
            if g.goal() {
                self.single(216 - self.scroll, 43 + (g.time >> 3 & 3), 68, 4);
            }
        }
        if g.wind() && g.time & 127 >= 24 {
            for i in 0..3 {
                let x = 90 + i * 24 + (g.time & 15);
                if x >= self.scroll {
                    self.single(
                        x - self.scroll + 8,
                        if g.gusting() { 89 - (g.time & 31) } else { 90 },
                        66,
                        2,
                    );
                }
            }
        }
        self.hud(g);
    }
}

pub fn sprites(g: &Game, keys: u8, seq: u8) {
    let mut layer = Layer {
        next: SHADOW,
        scroll: 0,
    };
    let flap = (seq >> 1) & 4;
    match g.mode {
        Mode::Play => {
            layer.scroll = g.scroll();
            layer.play(g, keys);
        }
        Mode::Title => layer.pair(21 + (seq >> 1), 48 + (seq >> 3 & 3), 16 + flap, 1),
        Mode::Victory if g.realm == 2 => {
            let distance = 72u8.saturating_sub(g.time >> 1).max(13);
            layer.pair(80 - distance, 68, 16 + flap, 1);
            layer.pair(80 + distance, 68, 40, 5 | 32);
        }
        Mode::Victory if g.realm == 0 => layer.pair(86, 62, 48, 6 | ((seq & 4) << 3)),
        Mode::Victory => layer.pair(80, 64 + (seq >> 3 & 3), 52, 5),
        Mode::Credits => {
            for i in 0..6 {
                layer.single(
                    59 + 10 * i,
                    101,
                    if g.runes & (1 << i) != 0 { 60 } else { 62 },
                    4,
                );
            }
        }
        _ => (),
    }
    // No more than 21 objects are live in any scene.
    while layer.next < SHADOW + 4 * 22 {
        put(layer.next, 0);
        layer.next += 4;
    }
}
