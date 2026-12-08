//! Scene return stack and change-scene exception payloads.
use super::{Error, Outcome, Vm};

#[repr(C)]
pub struct Scenes {
    entries: [[u8; 8]; 8],
    pub current: [u8; 3],
    depth: u8,
}

impl Scenes {
    pub(super) const EMPTY: Self = Self {
        entries: [[0; 8]; 8],
        current: [0; 3],
        depth: 0,
    };
    pub fn depth(&self) -> u8 {
        self.depth
    }
    pub fn entries(&self) -> &[[u8; 8]; 8] {
        &self.entries
    }

    /// Bank followed by a little-endian CPU address, as used by GBVM.
    pub fn change_target(&self) -> Option<[u8; 3]> {
        self.entries
            .get(usize::from(self.depth))
            .map(|e| [e[0], e[1], e[2]])
    }
}

impl Vm {
    pub fn scenes(&self) -> &Scenes {
        &self.scenes
    }
    pub fn scenes_mut(&mut self) -> &mut Scenes {
        &mut self.scenes
    }

    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.dispatch"
    )]
    pub(super) fn scene_step(&mut self, op: u8) -> Result<Outcome, Error> {
        match op {
            0x68 => {
                let e = self
                    .scenes
                    .entries
                    .get_mut(usize::from(self.scenes.depth))
                    .ok_or(Error::SceneStackFull)?;
                let player = &self.actors[0];
                e[..3].copy_from_slice(&self.scenes.current);
                e[3..5].copy_from_slice(&player.x.to_le_bytes());
                e[5..7].copy_from_slice(&player.y.to_le_bytes());
                e[7] = player.direction;
                self.scenes.depth += 1;
            }
            0x69 | 0x6a => {
                self.scenes.depth = if op == 0x6a {
                    0
                } else {
                    self.scenes
                        .depth
                        .checked_sub(1)
                        .ok_or(Error::SceneStackEmpty)?
                };
                let i = usize::from(self.scenes.depth);
                let e = &self.scenes.entries[i];
                self.actors[0].x = u16::from_le_bytes([e[3], e[4]]);
                self.actors[0].y = u16::from_le_bytes([e[5], e[6]]);
                self.actors[0].direction = e[7];
                // A host has no SM83 address for local state. Its payload
                // offset addresses entries(); on target the address is real WRAM.
                #[cfg(target_arch = "sm83")]
                let address = e.as_ptr() as u16;
                #[cfg(not(target_arch = "sm83"))]
                let address = i as u16 * 8;
                self.exception_bank = 1;
                return Ok(Outcome::Exception {
                    code: 2,
                    parameters: address,
                    len: 3,
                });
            }
            0x6b => self.scenes.depth = 0,
            _ => return Err(Error::UnsupportedOpcode(op)),
        }
        Ok(Outcome::Continue)
    }
}
