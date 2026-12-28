//! Scroll a ROM tile map using the hardware's wrapping 32×32 background.
use super::{write, Cell, FrameIo, Screen};

/// Pixel coordinates in the world. Actors use their top left corner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorldPoint {
    pub x: u16,
    pub y: u16,
}

impl WorldPoint {
    pub const fn at(Cell(x, y): Cell) -> Self {
        Self {
            x: x as u16 * 8,
            y: y as u16 * 8,
        }
    }
}

/// Immutable row-major tile IDs, one byte per cell. No RAM copy is needed.
pub struct World<'a> {
    tiles: &'a [u8],
    width: u8,
    height: u8,
    solid: [u8; 2],
}

impl<'a> World<'a> {
    /// Dimensions in tiles, from one screen (20×18) through 255×255.
    /// The entire slice must be addressable while the camera is in use.
    pub const fn new(tiles: &'a [u8], width: u8, height: u8, solid: [u8; 2]) -> Self {
        assert!(width >= 20 && height >= 18);
        assert!(tiles.len() == width as usize * height as usize);
        Self {
            tiles,
            width,
            height,
            solid,
        }
    }

    pub fn tile(&self, Cell(x, y): Cell) -> Option<u8> {
        if x >= self.width || y >= self.height {
            return None;
        }
        Some(self.tiles[usize::from(y) * usize::from(self.width) + usize::from(x)])
    }

    /// Check the entire 8×8 footprint, including partially covered tiles.
    pub fn fits(&self, p: WorldPoint) -> bool {
        if p.x > u16::from(self.width) * 8 - 8 || p.y > u16::from(self.height) * 8 - 8 {
            return false;
        }
        for y in [p.y / 8, p.y.div_ceil(8)] {
            for x in [p.x / 8, p.x.div_ceil(8)] {
                let t = self.tiles[usize::from(y) * usize::from(self.width) + usize::from(x)];
                if t == self.solid[0] || t == self.solid[1] {
                    return false;
                }
            }
        }
        true
    }

    /// One pixel per axis. Slide along a wall if only one axis is blocked.
    pub fn step(&self, pos: &mut WorldPoint, dx: i8, dy: i8) -> bool {
        self.step_box(pos, dx, dy, super::Hitbox::new(0, 0, 8, 8))
    }

    fn clamp(&self, p: WorldPoint) -> WorldPoint {
        WorldPoint {
            x: p.x.min(u16::from(self.width) * 8 - 160),
            y: p.y.min(u16::from(self.height) * 8 - 144),
        }
    }
}

/// A viewport over a world. Keep one camera per active background.
/// After replacing the background, create a new camera before scrolling again.
pub struct Camera<'a> {
    world: &'a World<'a>,
    origin: WorldPoint,
}

fn centered(player: WorldPoint) -> WorldPoint {
    WorldPoint {
        x: player.x.saturating_sub(76),
        y: player.y.saturating_sub(68),
    }
}

// Each hardware row has its own horizontal cache range, staggered by
// (row mod 8) pixels. Likewise for columns. A one-pixel move replaces
// only four offscreen cells per axis. The range is a pure function of the
// origin, so reversing partway through a tile needs no special recovery.
fn base(pixel: u16, slot: u8, extent: u8) -> u8 {
    let tile = ((pixel + u16::from(slot & 7)) / 8) as u8;
    tile.saturating_sub(6).min(extent.saturating_sub(32))
}

// Find the unique world coordinate in [base, base+32) with this hardware slot.
fn coordinate(pixel: u16, slot: u8, cross: u8, extent: u8) -> u8 {
    let start = base(pixel, cross, extent);
    start + (slot.wrapping_sub(start) & 31)
}

// Return the new world edge and the phase of the four affected slots.
fn edge(old: u16, new: u16, extent: u8) -> Option<(u8, u8)> {
    if old == new || extent <= 32 {
        return None;
    }
    let phase = (old.max(new) as u8).wrapping_neg() & 7;
    let next = base(new, phase, extent);
    if next == base(old, phase, extent) {
        return None;
    }
    Some((if new > old { next + 31 } else { next }, phase))
}

fn approach(old: u16, target: u16) -> u16 {
    match target.cmp(&old) {
        core::cmp::Ordering::Less => old - 1,
        core::cmp::Ordering::Equal => old,
        core::cmp::Ordering::Greater => old + 1,
    }
}

impl<'a> Camera<'a> {
    /// Load the initial background with the LCD off, centered on an 8×8 actor.
    /// Submit sprites and present once. Use this again for teleports.
    pub fn new(
        screen: &mut Screen<impl FrameIo>,
        world: &'a World<'a>,
        player: WorldPoint,
    ) -> Self {
        let camera = Self {
            world,
            origin: world.clamp(centered(player)),
        };
        screen.begin_load();
        screen.scrolling = true;
        for row in 0..world.height.min(32) {
            for col in 0..world.width.min(32) {
                let x = coordinate(camera.origin.x, col, row, world.width);
                let y = coordinate(camera.origin.y, row, col, world.height);
                camera.draw(screen, x, y);
            }
        }
        screen.push(write(0xff43, camera.origin.x as u8));
        screen.push(write(0xff42, camera.origin.y as u8));
        camera
    }

    /// World pixel at the top left of the display.
    pub fn origin(&self) -> WorldPoint {
        self.origin
    }

    /// Follow the top left of an 8×8 player. Call once per frame before sprites.
    pub fn follow(&mut self, screen: &mut Screen<impl FrameIo>, player: WorldPoint) {
        self.pan_to(screen, centered(player));
    }

    /// Move the viewport toward a top-left position by one pixel per axis.
    /// Clamps at the edges. Returns true once the clamped destination is reached.
    /// A diagonal needs at most ten writes including the two scroll registers.
    pub fn pan_to(&mut self, screen: &mut Screen<impl FrameIo>, target: WorldPoint) -> bool {
        let target = self.world.clamp(target);
        let old = self.origin;
        let x = approach(old.x, target.x);
        let y = approach(old.y, target.y);
        self.origin = WorldPoint { x, y };
        if let Some((col, phase)) = edge(old.x, x, self.world.width) {
            for i in 0..4 {
                let row = coordinate(y, phase + i * 8, col, self.world.height);
                if row < self.world.height {
                    self.draw(screen, col, row);
                }
            }
        }
        if let Some((row, phase)) = edge(old.y, y, self.world.height) {
            for i in 0..4 {
                let col = coordinate(x, phase + i * 8, row, self.world.width);
                if col < self.world.width {
                    self.draw(screen, col, row);
                }
            }
        }
        if old.x != x {
            screen.push(write(0xff43, x as u8));
        }
        if old.y != y {
            screen.push(write(0xff42, y as u8));
        }
        self.origin == target
    }

    fn draw(&self, screen: &mut Screen<impl FrameIo>, x: u8, y: u8) {
        let address = 0x9800 + u16::from(y & 31) * 32 + u16::from(x & 31);
        let tile =
            self.world.tiles[usize::from(y) * usize::from(self.world.width) + usize::from(x)];
        screen.push(write(address, tile));
    }

    /// Position an 8×8 world sprite, including partially visible edges. Fully
    /// offscreen actors hide their slot. Use Screen::sprite for a fixed HUD.
    pub fn sprite(
        &self,
        screen: &mut Screen<impl FrameIo>,
        slot: u8,
        pos: WorldPoint,
        tile: u8,
        flip_x: bool,
    ) {
        let x = pos.x.saturating_add(8).saturating_sub(self.origin.x);
        let y = pos.y.saturating_add(16).saturating_sub(self.origin.y);
        let visible = (1..168).contains(&x) && (9..160).contains(&y);
        if visible {
            screen.show_object(
                slot,
                [y as u8, x as u8, tile, if flip_x { 0x20 } else { 0 }],
            );
        } else {
            screen.sprite(slot, None);
        }
    }
}

impl World<'_> {
    /// Test all covered tiles, including interior cells of large actors.
    #[inline(always)]
    pub fn fits_box(&self, pos: WorldPoint, hitbox: super::Hitbox) -> bool {
        if hitbox.width == 8 && hitbox.height == 8 {
            return self.fits(WorldPoint {
                x: pos.x.saturating_add(u16::from(hitbox.x)),
                y: pos.y.saturating_add(u16::from(hitbox.y)),
            });
        }
        hitbox.fits(pos, self.tiles, self.width, self.height, self.solid)
    }

    /// Move up to one pixel per axis. Resolve the horizontal axis first for wall sliding.
    #[inline(always)]
    pub fn step_box(&self, pos: &mut WorldPoint, dx: i8, dy: i8, hitbox: super::Hitbox) -> bool {
        let start = *pos;
        if dx != 0 {
            let x = pos.x.saturating_add_signed(i16::from(dx.signum()));
            if self.fits_box(WorldPoint { x, ..*pos }, hitbox) {
                pos.x = x;
            }
        }
        if dy != 0 {
            let y = pos.y.saturating_add_signed(i16::from(dy.signum()));
            if self.fits_box(WorldPoint { y, ..*pos }, hitbox) {
                pos.y = y;
            }
        }
        *pos != start
    }
}
