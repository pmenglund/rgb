//! Allocation-free helpers for fixed rooms and scrolling 8×8-tile worlds.
//! Point uses screen pixels and WorldPoint uses world pixels. Both refer to
//! the top-left corner. Cells are zero-based tile coordinates.
#![no_std]
#![forbid(unsafe_code)]

mod camera;
mod metasprite;
pub use camera::{Camera, World, WorldPoint};
pub use metasprite::{Hitbox, Metasprite};
pub mod audio;
pub mod rules;

use rgb_hal::{FrameIo, VideoAddress, VideoWrite};

#[derive(Clone, Copy)]
#[repr(u8)]
pub enum Button {
    Right = 1,
    Left = 2,
    Up = 4,
    Down = 8,
    A = 16,
    B = 32,
    Select = 64,
    Start = 128,
}

#[derive(Default, Clone, Copy)]
pub struct Input {
    now: u8,
    previous: u8,
}

impl Input {
    pub fn sample(&mut self, buttons: u8) {
        self.previous = self.now;
        self.now = buttons;
    }
    pub fn held(self, button: Button) -> bool {
        self.now & button as u8 != 0
    }
    pub fn pressed(self, button: Button) -> bool {
        self.now & !self.previous & button as u8 != 0
    }

    /// Prefer horizontal motion on a diagonal. Opposite directions cancel.
    pub fn direction(self) -> (i8, i8) {
        match self.now & 3 {
            1 => (1, 0),
            2 => (-1, 0),
            _ => match self.now & 12 {
                4 => (0, -1),
                8 => (0, 1),
                _ => (0, 0),
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell(pub u8, pub u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Point {
    pub x: u8,
    pub y: u8,
}

impl Point {
    pub const fn at(Cell(x, y): Cell) -> Self {
        assert!(x < 20 && y < 18);
        Self { x: x * 8, y: y * 8 }
    }
    pub fn overlaps(self, other: Self) -> bool {
        self.x.abs_diff(other.x) < 8 && self.y.abs_diff(other.y) < 8
    }
    /// The cell beneath the center of an eight-pixel sprite.
    pub fn cell(self) -> Cell {
        Cell(self.x.saturating_add(4) / 8, self.y.saturating_add(4) / 8)
    }

    /// Move one pixel at a time, sliding along walls without tunnelling.
    pub fn move_by(&mut self, map: &Map, dx: i8, dy: i8) -> bool {
        let start = *self;
        for _ in 0..dx.unsigned_abs() {
            let x = self.x.wrapping_add_signed(dx.signum());
            if !map.fits(Self { x, y: self.y }) {
                break;
            }
            self.x = x;
        }
        for _ in 0..dy.unsigned_abs() {
            let y = self.y.wrapping_add_signed(dy.signum());
            if !map.fits(Self { x: self.x, y }) {
                break;
            }
            self.y = y;
        }
        *self != start
    }
}

/// A room costs 360 bytes of ROM. The two solid tile IDs are author-selected.
pub struct Map<'a> {
    pub tiles: &'a [u8; 360],
    pub solid: [u8; 2],
}

impl Map<'_> {
    pub fn tile(&self, Cell(x, y): Cell) -> Option<u8> {
        if x >= 20 || y >= 18 {
            return None;
        }
        Some(self.tiles[y as usize * 20 + x as usize])
    }
    pub fn fits(&self, Point { x, y }: Point) -> bool {
        if x > 152 || y > 136 {
            return false;
        }
        for row in [y / 8, y.div_ceil(8)] {
            for col in [x / 8, x.div_ceil(8)] {
                let tile = self.tiles[row as usize * 20 + col as usize];
                if tile == self.solid[0] || tile == self.solid[1] {
                    return false;
                }
            }
        }
        true
    }
}

/// Inventory and other persistent state stay with the game, outside the scene.
pub struct Scene {
    pub room: u8,
    pub player: Point,
}

#[derive(Clone, Copy)]
pub struct Exit {
    pub at: Cell,
    pub to: u8,
    pub spawn: Cell,
}

impl Scene {
    /// Validate the destination before committing either the spawn or the room.
    pub fn enter(&mut self, maps: &[Map], exit: Exit) -> bool {
        if self.player.cell() != exit.at || exit.spawn.0 >= 20 || exit.spawn.1 >= 18 {
            return false;
        }
        let Some(map) = maps.get(exit.to as usize) else {
            return false;
        };
        let spawn = Point::at(exit.spawn);
        if !map.fits(spawn) {
            return false;
        }
        self.room = exit.to;
        self.player = spawn;
        true
    }
}

/// A looping strip of consecutive sprite tiles.
#[derive(Clone, Copy)]
pub struct Animation {
    pub first: u8,
    pub frames: u8,
    pub ticks: u8,
}

impl Animation {
    pub fn tile(self, clock: u8) -> u8 {
        self.first
            .saturating_add((clock / self.ticks.max(1)) % self.frames.max(1))
    }
}

#[derive(Clone, Copy)]
pub struct Sprite {
    pub pos: Point,
    pub tile: u8,
    pub flip_x: bool,
}

const fn write(addr: u16, value: u8) -> VideoWrite {
    VideoWrite {
        address: match VideoAddress::new(addr) {
            Some(a) => a,
            None => panic!("invalid video address"),
        },
        value,
    }
}

/// Bounded drawing batch. Each sprite takes up to four writes, a background tile one.
/// Present once per update. Additional batches may cost additional VBlanks.
pub struct Screen<P> {
    port: P,
    input: Input,
    writes: [VideoWrite; 16],
    count: usize,
    objects: [[u8; 4]; 40],
    loading: bool,
    scrolling: bool,
    before_load: Option<fn()>,
}

impl<P: FrameIo> Screen<P> {
    /// Own the DMG display. Upload a combined background and object tile bank.
    /// Call draw_room or Camera::new, then present to start the display.
    pub fn new(port: P, tiles: &[u8]) -> Self {
        assert!(tiles.len() <= 4096 && tiles.len() % 16 == 0);
        let mut s = Self {
            port,
            input: Input::default(),
            writes: [write(0x8000, 0); 16],
            count: 0,
            objects: [[0; 4]; 40],
            loading: true,
            scrolling: false,
            before_load: None,
        };
        s.send(&[write(0xff40, 0)]);
        for (i, &b) in tiles.iter().enumerate() {
            s.push(write(0x8000 + i as u16, b));
        }
        // Hide every unused object before enabling OBJ display.
        for i in 0..40 {
            s.push(write(0xfe00 + i * 4, 0));
        }
        for reg in [0xff42, 0xff43] {
            s.push(write(reg, 0));
        }
        for reg in [0xff47, 0xff48, 0xff49] {
            s.push(write(reg, 0xe4));
        }
        s.flush();
        s
    }

    pub fn input(&self) -> Input {
        self.input
    }

    fn send(&mut self, mut batch: &[VideoWrite]) {
        loop {
            let n = self.port.end_frame(batch);
            if n == batch.len() {
                return;
            }
            assert!(self.port.supports_video(batch[n].address));
            batch = &batch[n..];
        }
    }
    fn flush(&mut self) {
        let mut i = 0;
        while i < self.count {
            i += self.port.end_frame(&self.writes[i..self.count]);
            assert!(i == self.count || self.port.supports_video(self.writes[i].address));
        }
        self.count = 0;
    }
    fn push(&mut self, w: VideoWrite) {
        if self.count == self.writes.len() {
            self.flush();
        }
        self.writes[self.count] = w;
        self.count += 1;
    }
    /// Invalidate external frame observations before the LCD is switched off.
    pub fn on_room_load(&mut self, notify: fn()) {
        self.before_load = Some(notify);
    }

    fn begin_load(&mut self) {
        if let Some(notify) = self.before_load {
            notify();
        }
        if !self.loading {
            self.flush();
            self.send(&[write(0xff40, 0)]);
            self.loading = true;
        }
    }

    /// Replace the map with the LCD off. Submit actors before present().
    pub fn draw_room(&mut self, map: &Map) {
        self.begin_load();
        if self.scrolling {
            self.push(write(0xff42, 0));
            self.push(write(0xff43, 0));
            self.scrolling = false;
        }
        for (y, row) in map.tiles.chunks_exact(20).enumerate() {
            for (x, &tile) in row.iter().enumerate() {
                self.draw_tile(Cell(x as u8, y as u8), tile);
            }
        }
    }
    pub fn draw_tile(&mut self, Cell(x, y): Cell, tile: u8) {
        assert!(x < 20 && y < 18);
        self.push(write(0x9800 + u16::from(y) * 32 + u16::from(x), tile));
    }
    /// Load a room that fits the hardware background in full. The caller supplies
    /// the tile-aligned viewport with scroll_background before presenting.
    pub fn load_background(&mut self, tiles: &[u8], width: u8) {
        assert!((20..=32).contains(&width));
        let stride = width as usize;
        assert!((stride * 18..=stride * 32).contains(&tiles.len()) && tiles.len() % stride == 0);
        self.begin_load();
        self.scrolling = true;
        // Stream whole rows while the LCD is off. The map dimensions above
        // bound every write, including the last cell at 0x9bff.
        let mut base = 0x9800;
        for row in tiles.chunks_exact(stride) {
            for (x, &tile) in row.iter().enumerate() {
                self.push(write(base + x as u16, tile));
            }
            base += 32;
        }
    }

    /// Write a world-space cell on the 32 × 32 hardware background.
    pub fn background_tile(&mut self, Cell(x, y): Cell, tile: u8) {
        assert!(x < 32 && y < 32);
        self.push(write(0x9800 + u16::from(y) * 32 + u16::from(x), tile));
    }

    /// Pan a loaded background without wrapping past its hardware edges.
    pub fn scroll_background(&mut self, Cell(x, y): Cell) {
        assert!(self.scrolling && x <= 12 && y <= 14);
        self.push(write(0xff43, x * 8));
        self.push(write(0xff42, y * 8));
    }

    /// Persistent object slots 0..39. Pass None to hide a previously drawn actor.
    pub fn sprite(&mut self, slot: u8, sprite: Option<Sprite>) {
        assert!(slot < 40);
        let base = 0xfe00 + u16::from(slot) * 4;
        if let Some(Sprite { pos, tile, flip_x }) =
            sprite.filter(|s| s.pos.x < 160 && s.pos.y < 144)
        {
            let next = [pos.y + 16, pos.x + 8, tile, if flip_x { 0x20 } else { 0 }];
            self.show_object(slot, next);
        } else if self.objects[slot as usize][0] != 0 {
            self.push(write(base, 0));
            self.objects[slot as usize][0] = 0;
        }
    }

    // Keep the common hidden-slot path free of extra sprite conversions.
    // Share only the visible writes with the world camera.
    #[inline(always)]
    fn show_object(&mut self, slot: u8, next: [u8; 4]) {
        assert!(slot < 40);
        let base = 0xfe00 + u16::from(slot) * 4;
        let old = self.objects[slot as usize];
        // A hidden slot's other bytes may contain boot-time garbage.
        for i in 0..4 {
            if old[0] == 0 || old[i] != next[i] {
                self.push(write(base + i as u16, next[i]));
            }
        }
        self.objects[slot as usize] = next;
    }

    /// Flush pending changes. True means the LCD just restarted and the first
    /// complete picture of the new map is still pending.
    pub fn present(&mut self) -> bool {
        let restarted = self.loading;
        if self.loading {
            self.push(write(0xff40, 0x93));
            self.loading = false;
        }
        if self.count == 0 {
            self.port.end_frame(&[]);
        } else {
            self.flush();
        }
        self.input.sample(self.port.joypad());
        restarted
    }
}

/// Channel two square wave with a hardware volume fade. Period is the
/// 11-bit DMG register value. Decay is measured in 1/64 second steps.
#[derive(Clone, Copy)]
pub struct Effect {
    pub period: u16,
    pub volume: u8,
    pub decay: u8,
}

impl<P: FrameIo + rgb_hal::GameIo> Screen<P> {
    pub fn play(&mut self, effect: Effect) {
        self.port.pulse(
            effect.period.min(2047),
            (effect.volume.min(15) << 4) | effect.decay.clamp(1, 7),
        );
    }

    /// Read the most recent intact checkpoint. Use a distinct version for
    /// incompatible layouts. Keep the returned file for subsequent writes.
    pub fn open_save(&mut self, version: u8) -> (SaveFile, Option<[u8; 6]>) {
        SaveFile::open(&mut self.port, version)
    }

    /// Load the current format first. Fall back to one explicitly supported
    /// predecessor without writing either slot. The next save alternates from
    /// that generation, so a failed upgrade leaves the old checkpoint intact.
    pub fn open_save_migrating(
        &mut self,
        version: u8,
        previous: u8,
        migrate: impl FnOnce([u8; 6]) -> Option<[u8; 6]>,
    ) -> (SaveFile, Option<[u8; 6]>) {
        let current = self.open_save(version);
        if current.1.is_some() || previous == version {
            return current;
        }
        let (mut file, payload) = self.open_save(previous);
        file.version = version;
        (file, payload.and_then(migrate))
    }

    pub fn save(&mut self, file: &mut SaveFile, payload: [u8; 6]) -> bool {
        file.store(&mut self.port, payload)
    }
}

pub struct SaveFile {
    version: u8,
    generation: u8,
}

fn check(bytes: &[u8]) -> u8 {
    bytes
        .iter()
        .fold(0x73u8, |sum, byte| sum.rotate_left(1).wrapping_add(*byte))
}

impl SaveFile {
    fn open(io: &mut impl rgb_hal::GameIo, version: u8) -> (Self, Option<[u8; 6]>) {
        let mut file = Self {
            version,
            generation: 0,
        };
        let mut latest = None;
        for second in [false, true] {
            let data = io.read_slot(second);
            if data[0] == 0xb6
                && data[1] == version
                && data[2] & 1 == second as u8
                && data[9] == check(&data[1..9])
                && (latest.is_none() || data[2].wrapping_sub(file.generation) < 128)
            {
                file.generation = data[2];
                latest = Some(data[3..9].try_into().unwrap());
            }
        }
        (file, latest)
    }

    fn store(&mut self, io: &mut impl rgb_hal::GameIo, payload: [u8; 6]) -> bool {
        let next = self.generation.wrapping_add(1);
        let mut data = [0xb6, self.version, next, 0, 0, 0, 0, 0, 0, 0];
        data[3..9].copy_from_slice(&payload);
        data[9] = check(&data[1..9]);
        if !io.write_slot(next & 1 != 0, &data) {
            return false;
        }
        self.generation = next;
        true
    }
}
