//! Projectile definition loading and the five-slot Game Boy projectile pool.
use super::{graphics::Far, instructions::sine, Cartridge, Error, Stream, Vm};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Projectile {
    pub position: [[u8; 2]; 2],
    pub delta: [[u8; 2]; 2],
    pub frame: u8,
    pub start: u8,
    pub end: u8,
    pub definition: [u8; 28],
    pub next: u8,
}
impl Projectile {
    const EMPTY: Self = Self {
        position: [[0; 2]; 2],
        delta: [[0; 2]; 2],
        frame: 0,
        start: 0,
        end: 0,
        definition: [0; 28],
        next: 0,
    };
}
#[repr(C)]
pub struct Projectiles {
    pub definitions: [[u8; 28]; 5],
    pub slots: [Projectile; 5],
    pub active: u8,
    pub free: u8,
    pub sprite_count: u8,
    pub base_tiles: [u8; 64],
}
impl Projectiles {
    pub const EMPTY: Self = Self {
        definitions: [[0; 28]; 5],
        slots: {
            let mut slots = [Projectile::EMPTY; 5];
            let mut i = 0;
            while i < 5 {
                slots[i].next = i as u8;
                i += 1;
            }
            slots
        },
        active: 0,
        free: 5,
        sprite_count: 0,
        base_tiles: [0; 64],
    };
    pub fn reset_pool(&mut self) {
        self.active = 0;
        for (i, slot) in self.slots.iter_mut().enumerate() {
            slot.next = i as u8;
        }
        self.free = 5;
    }
}

#[cfg_attr(
    all(feature = "native-sm83", target_arch = "sm83"),
    link_section = ".rgb.motion"
)]
fn displacement(angle: u8, distance: u16) -> [i16; 2] {
    match angle {
        0 => [0, (distance as i16).wrapping_neg()],
        64 => [distance as i16, 0],
        128 => [0, distance as i16],
        192 => [(distance as i16).wrapping_neg(), 0],
        _ => {
            // SDCC rounds each 255-subpixel segment independently.
            let component = |s: i16| {
                let chunks = (distance / 255) as i16;
                ((s * 255) >> 7)
                    .wrapping_mul(chunks)
                    .wrapping_add((s * (distance % 255) as i16) >> 7)
            };
            [
                component(sine(angle)),
                component(sine(angle.wrapping_add(64))).wrapping_neg(),
            ]
        }
    }
}
impl Vm {
    pub fn projectiles(&self) -> &Projectiles {
        &self.projectiles
    }
    pub fn projectiles_mut(&mut self) -> &mut Projectiles {
        &mut self.projectiles
    }
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        inline(never),
        link_section = ".rgb.motion"
    )]
    fn projectile_banked(
        &mut self,
        op: u8,
        s: &mut Stream<'_, impl Cartridge>,
    ) -> Result<(), Error> {
        if op == 0x81 {
            let address = s.word()?;
            let bank = s.byte()?;
            let source = s.byte()?;
            let index = s.byte()?;
            let input = Far { bank, address }.at(28 * u16::from(source));
            let scene = Far::from_bytes(self.scenes.current);
            let sprites = scene.at(29).pointer(s.cart)?;
            let mut bytes = [0; 28];
            for (i, b) in bytes.iter_mut().enumerate() {
                *b = input.at(i as u16).byte(s.cart)?;
            }
            bytes[13] = 0;
            for i in 0..self.projectiles.sprite_count.min(64) {
                if sprites.at(u16::from(i) * 3).pointer(s.cart)?.bytes() == bytes[9..12] {
                    bytes[13] = self.projectiles.base_tiles[usize::from(i)];
                    break;
                }
            }
            *self
                .projectiles
                .definitions
                .get_mut(usize::from(index))
                .ok_or(Error::InvalidProjectile(index))? = bytes;
            return Ok(());
        }
        let reference = s.word()? as i16;
        let index = s.byte()?;
        let head = self.projectiles.free;
        if head == 0 {
            return Ok(());
        }
        let p = self.span(reference, 3)?;
        let x = self.read_word(p);
        let y = self.read_word(p.offset(1));
        let angle = self.read_word(p.offset(2)) as u8;
        let def = *self
            .projectiles
            .definitions
            .get(usize::from(index))
            .ok_or(Error::InvalidProjectile(index))?;
        let dir = match angle {
            32..=96 => 1,
            97..=159 => 0,
            160..=224 => 3,
            _ => 2,
        };
        let start = def[14 + dir * 2];
        let end = def[15 + dir * 2].wrapping_add(1);
        let offset = displacement(angle, u16::from_le_bytes([def[24], def[25]]));
        let speed = displacement(angle, u16::from(def[23]));
        let slot = &mut self.projectiles.slots[usize::from(head - 1)];
        self.projectiles.free = slot.next;
        *slot = Projectile {
            position: [
                x.wrapping_add(offset[0] as u16).to_le_bytes(),
                y.wrapping_add(offset[1] as u16).to_le_bytes(),
            ],
            delta: speed.map(i16::to_le_bytes),
            frame: start,
            start,
            end,
            definition: def,
            next: self.projectiles.active,
        };
        self.projectiles.active = head;
        Ok(())
    }
    pub(super) fn projectile_step(
        &mut self,
        op: u8,
        s: &mut Stream<'_, impl Cartridge>,
    ) -> Result<(), Error> {
        #[cfg(all(feature = "native-sm83", target_arch = "sm83"))]
        {
            let banks = s.cart.code_banks().ok_or(Error::UnavailableMapper)?;
            unsafe { banks.run(5, || self.projectile_banked(op, s)) }
        }
        #[cfg(not(all(feature = "native-sm83", target_arch = "sm83")))]
        self.projectile_banked(op, s)
    }
}
