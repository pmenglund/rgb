use crate::{Error, Identity, Result, digest};
use rgb_emulator::Machine;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "lowercase")]
pub enum Field {
    U8(u8),
    U16le(u16),
    Bool(bool),
}
pub type Objects = BTreeMap<String, BTreeMap<String, Field>>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Game {
    Available {
        available: bool,
        schema: u8,
        game_update: u16,
        objects: Objects,
    },
    Unavailable {
        available: bool,
        reason: String,
    },
}
impl Game {
    pub fn unavailable(reason: &str) -> Self {
        Self::Unavailable {
            available: false,
            reason: reason.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Region {
    pub start: u16,
    pub end: u16,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cpu {
    pub af: u16,
    pub bc: u16,
    pub de: u16,
    pub hl: u16,
    pub pc: u16,
    pub sp: u16,
    pub ime: bool,
    pub ie: u8,
    #[serde(rename = "if")]
    pub flags: u8,
    pub rom_bank: u8,
    pub ram_bank: Option<u8>,
    pub buttons: u8,
    pub unavailable: Vec<Region>,
}
impl Cpu {
    fn sample(m: &Machine) -> Self {
        let r = m.registers();
        let mut unavailable: Vec<_> = [
            (0xa000, 0xbfff, "no_cartridge_ram"),
            (0xfea0, 0xfeff, "unusable"),
            (0xff01, 0xff03, "unsupported_io"),
            (0xff08, 0xff0e, "unsupported_io"),
            (0xff15, 0xff15, "unsupported_io"),
            (0xff1f, 0xff1f, "unsupported_io"),
            (0xff27, 0xff2f, "unsupported_io"),
        ]
        .map(|(start, end, reason)| Region {
            start,
            end,
            reason: reason.into(),
        })
        .into();
        let missing: &[(u16, u16)] = if m.is_cgb() {
            &[
                (0xff4c, 0xff4c),
                (0xff4e, 0xff4e),
                (0xff50, 0xff54),
                (0xff56, 0xff67),
                (0xff6d, 0xff6f),
                (0xff71, 0xff75),
                (0xff78, 0xff7f),
            ]
        } else {
            &[(0xff4c, 0xff7f)]
        };
        unavailable.extend(missing.iter().map(|&(start, end)| Region {
            start,
            end,
            reason: "unsupported_io".into(),
        }));
        Self {
            af: u16::from_be_bytes([r.a, r.f]),
            bc: r.bc,
            de: r.de,
            hl: r.hl,
            pc: r.pc,
            sp: r.sp,
            ime: r.ime,
            ie: m.peek(0xffff),
            flags: m.peek(0xff0f),
            rom_bank: m.bank(),
            ram_bank: None,
            buttons: m.buttons(),
            unavailable,
        }
    }
}

const PAGE: usize = 1024;
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub identity: Arc<Identity>,
    pub frame: u64,
    pub cycle: u64,
    pub cpu: Cpu,
    pub game: Game,
    pub pixels: Arc<[u8]>,
    pub rgb_sha256: String,
    pages: Vec<Arc<[u8; PAGE]>>,
    pub interrupts: u64,
    pub irq_line: Option<u8>,
    pub writes: rgb_emulator::Writes,
}

impl Snapshot {
    pub(crate) fn new(
        m: &Machine,
        identity: Arc<Identity>,
        previous: Option<&Self>,
        game: Game,
        writes: rgb_emulator::Writes,
    ) -> Self {
        let rgb = m.pixels().expect("completed frame");
        let (pixels, rgb_sha256) = match previous.filter(|p| &*p.pixels == rgb) {
            Some(p) => (p.pixels.clone(), p.rgb_sha256.clone()),
            None => (Arc::from(rgb), digest(rgb)),
        };
        let pages = (0..65536 / PAGE)
            .map(|i| {
                let start = (i * PAGE) as u16;
                let fallback;
                let bytes: &[u8; PAGE] = match m.peek_slice(start, PAGE) {
                    Some(view) => view.try_into().unwrap(),
                    None => {
                        fallback = std::array::from_fn(|j| m.peek(start + j as u16));
                        &fallback
                    }
                };
                match previous
                    .map(|p| &p.pages[i])
                    .filter(|prior| &***prior == bytes)
                {
                    Some(page) => page.clone(),
                    None => Arc::new(*bytes),
                }
            })
            .collect();
        Self {
            identity,
            frame: m.frames(),
            cycle: m.cycles(),
            cpu: Cpu::sample(m),
            game,
            pixels,
            rgb_sha256,
            pages,
            interrupts: m.vblank_interrupts(),
            irq_line: m.last_vblank_interrupt_line(),
            writes,
        }
    }

    pub fn read(&self, start: u16, len: usize) -> Result<Vec<u8>> {
        if !(1..=4096).contains(&len) || start as usize + len > 65536 {
            return Err(Error::InvalidRange);
        }
        let end = start as usize + len;
        if let Some(region) = self
            .cpu
            .unavailable
            .iter()
            .find(|r| start <= r.end && (r.start as usize) < end)
        {
            return Err(Error::Unavailable(region.clone()));
        }
        Ok((start as usize..end)
            .map(|i| self.pages[i / PAGE][i % PAGE])
            .collect())
    }

    pub(crate) fn memory(&self) -> Vec<u8> {
        self.pages.iter().flat_map(|p| p.iter().copied()).collect()
    }

    pub fn png(&self) -> std::result::Result<Vec<u8>, png::EncodingError> {
        let mut bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut bytes, 160, 144);
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.write_header()?.write_image_data(&self.pixels)?;
        }
        Ok(bytes)
    }
}

#[derive(Debug, Clone)]
pub struct Capture {
    pub id: String,
    pub snapshot: Arc<Snapshot>,
}
