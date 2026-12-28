//! Rectangular actors made of 8×8 hardware objects. No allocation or OAM shadow copy.
// SPDX-License-Identifier: MIT
use super::{write, Camera, FrameIo, Map, Point, Screen, WorldPoint};

/// Pixel offsets from the top left of an actor. The box stays fixed when facing left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hitbox {
    pub(super) x: u8,
    pub(super) y: u8,
    pub(super) width: u8,
    pub(super) height: u8,
}

impl Hitbox {
    pub const fn new(x: u8, y: u8, width: u8, height: u8) -> Self {
        assert!(width > 0 && height > 0);
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Touching edges are allowed. Positions refer to the artwork, not the box.
    pub fn overlaps(self, a: WorldPoint, other: Self, b: WorldPoint) -> bool {
        let ax = u32::from(a.x) + u32::from(self.x);
        let ay = u32::from(a.y) + u32::from(self.y);
        let bx = u32::from(b.x) + u32::from(other.x);
        let by = u32::from(b.y) + u32::from(other.y);
        ax < bx + u32::from(other.width)
            && bx < ax + u32::from(self.width)
            && ay < by + u32::from(other.height)
            && by < ay + u32::from(self.height)
    }
}

/// A frame occupies consecutive tiles in row order, followed by its mirror.
/// Reserve slots() consecutive OAM entries for the entire lifetime of the actor.
#[derive(Clone, Copy)]
pub struct Metasprite {
    first: u8,
    width: u8,
    height: u8,
    frames: u8,
    ticks: u8,
    hitbox: Hitbox,
}

impl Metasprite {
    /// Dimensions are pixels. Invalid tile ranges and oversized actors fail at construction.
    pub const fn new(
        first: u8,
        width: u8,
        height: u8,
        frames: u8,
        ticks: u8,
        hitbox: Hitbox,
    ) -> Self {
        assert!(width > 0 && width % 8 == 0 && width <= 80);
        assert!(height > 0 && height % 8 == 0 && height <= 144);
        let count = (width / 8) as u16 * (height / 8) as u16;
        assert!(count <= 40 && frames > 0 && ticks > 0);
        assert!(first as u16 + count * 2 * frames as u16 <= 256);
        assert!(hitbox.x as u16 + hitbox.width as u16 <= width as u16);
        assert!(hitbox.y as u16 + hitbox.height as u16 <= height as u16);
        Self {
            first,
            width,
            height,
            frames,
            ticks,
            hitbox,
        }
    }

    /// Decode the nine-byte descriptor emitted by the RGB asset compiler.
    pub const fn from_bytes(bytes: &[u8; 9]) -> Self {
        let [first, w, h, frames, ticks, x, y, bw, bh] = *bytes;
        Self::new(first, w, h, frames, ticks, Hitbox::new(x, y, bw, bh))
    }

    pub const fn slots(self) -> u8 {
        (self.width / 8) * (self.height / 8)
    }
    pub const fn dimensions(self) -> (u8, u8) {
        (self.width, self.height)
    }
    pub const fn hitbox(self) -> Hitbox {
        self.hitbox
    }
    /// Return the pose at the given animation tick. Use zero when standing still.
    #[inline(always)]
    pub fn frame(&self, tick: u16) -> u8 {
        ((tick / u16::from(self.ticks)) % u16::from(self.frames)) as u8
    }
    /// Advance an animation without division on the target CPU. Reset both
    /// counters to zero when stopping or switching animations.
    pub fn advance(&self, frame: &mut u8, elapsed: &mut u8) {
        *elapsed = elapsed.saturating_add(1);
        if *elapsed >= self.ticks {
            *elapsed = 0;
            *frame = frame.wrapping_add(1);
            if *frame >= self.frames {
                *frame = 0;
            }
        }
    }
    /// Convert the visual center to the 8×8 focus point used by Camera::new and follow.
    #[inline(always)]
    pub fn focus(&self, pos: WorldPoint) -> WorldPoint {
        WorldPoint {
            x: pos.x.saturating_add(u16::from(self.width / 2 - 4)),
            y: pos.y.saturating_add(u16::from(self.height / 2 - 4)),
        }
    }

    /// Remove all parts when despawning or before reusing a range for a smaller actor.
    pub fn hide(&self, screen: &mut Screen<impl FrameIo>, first_slot: u8) {
        assert!(
            first_slot <= 40 - self.slots(),
            "metasprite exceeds 40 hardware slots"
        );
        for i in 0..self.slots() {
            screen.sprite(first_slot + i, None);
        }
    }

    /// Draw in screen coordinates. Negative positions clip at the top and left.
    #[inline(always)]
    pub fn draw(
        &self,
        screen: &mut Screen<impl FrameIo>,
        first_slot: u8,
        pos: (i16, i16),
        frame: u8,
        left: bool,
    ) {
        assert!(
            first_slot <= 40 - self.slots(),
            "metasprite exceeds 40 hardware slots"
        );
        assert!(frame < self.frames);
        let base = self.first + (2 * frame + u8::from(left)) * self.slots();
        // The common case is a fully visible actor. A tracking camera often
        // leaves only the tile number dirty, even during diagonal movement.
        if (0..=160 - i16::from(self.width)).contains(&pos.0)
            && (0..=144 - i16::from(self.height)).contains(&pos.1)
        {
            let mut slot = first_slot;
            let mut tile = base;
            for row in 0..self.height / 8 {
                let y = pos.1 as u8 + 16 + row * 8;
                for col in 0..self.width / 8 {
                    let x = pos.0 as u8 + 8 + col * 8;
                    let old = &mut screen.objects[slot as usize];
                    if old[0] == y && old[1] == x && old[3] == 0 {
                        if old[2] != tile {
                            old[2] = tile;
                            screen.push(write(0xfe02 + 4 * u16::from(slot), tile));
                        }
                    } else {
                        screen.show_object(slot, [y, x, tile, 0]);
                    }
                    tile = tile.wrapping_add(1);
                    slot += 1;
                }
            }
            return;
        }
        let mut part = 0;
        for row in 0..self.height / 8 {
            let y = pos.1.saturating_add(i16::from(row) * 8);
            for col in 0..self.width / 8 {
                let x = pos.0.saturating_add(i16::from(col) * 8);
                let slot = first_slot + part;
                if (-7..160).contains(&x) && (-7..144).contains(&y) {
                    screen.show_object(slot, [(y + 16) as u8, (x + 8) as u8, base + part, 0]);
                } else {
                    screen.sprite(slot, None);
                }
                part += 1;
            }
        }
    }
}

impl Camera<'_> {
    /// Keep the sprite's slot range stable while it crosses screen edges.
    #[inline(always)]
    pub fn metasprite(
        &self,
        screen: &mut Screen<impl FrameIo>,
        first_slot: u8,
        actor: &Metasprite,
        pos: WorldPoint,
        frame: u8,
        left: bool,
    ) {
        let origin = self.origin();
        // Legal worlds fit in signed 16-bit pixels. Clamp invalid far coordinates
        // before conversion so they cannot wrap into the viewport.
        let local = |p: u16, o: u16| p.min(i16::MAX as u16) as i16 - o as i16;
        actor.draw(
            screen,
            first_slot,
            (local(pos.x, origin.x), local(pos.y, origin.y)),
            frame,
            left,
        );
    }
}

impl Hitbox {
    #[inline(always)]
    pub(super) fn fits(
        self,
        pos: WorldPoint,
        tiles: &[u8],
        cols: u8,
        rows: u8,
        solid: [u8; 2],
    ) -> bool {
        let x = pos.x.saturating_add(u16::from(self.x));
        let y = pos.y.saturating_add(u16::from(self.y));
        let right = x.saturating_add(u16::from(self.width - 1));
        let bottom = y.saturating_add(u16::from(self.height - 1));
        if right >= u16::from(cols) * 8 || bottom >= u16::from(rows) * 8 {
            return false;
        }
        for row in y / 8..=bottom / 8 {
            let offset = row as usize * cols as usize;
            for col in x / 8..=right / 8 {
                let tile = tiles[offset + col as usize];
                if solid.contains(&tile) {
                    return false;
                }
            }
        }
        true
    }
}

impl Map<'_> {
    pub fn fits_box(&self, pos: Point, hitbox: Hitbox) -> bool {
        hitbox.fits(
            WorldPoint {
                x: pos.x.into(),
                y: pos.y.into(),
            },
            self.tiles,
            20,
            18,
            self.solid,
        )
    }
}
