//! Interactive, read-only debugger for RGB Pocket. One JSON command per line.
// SPDX-License-Identifier: MIT
use rgb_emulator::{Machine, CGB_ENTRY, DMG_ENTRY, FRAME_CYCLES};
use serde_json::{json, Value};
use std::{fs, path::Path};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// Match RGB Pocket sessions. Dual-mode cartridges retain the DMG profile.
pub fn machine(bytes: Vec<u8>) -> std::result::Result<Machine, rgb_emulator::LoadError> {
    let profile = if bytes.get(0x143).is_some_and(|v| v & 0xc0 == 0xc0) {
        CGB_ENTRY
    } else {
        DMG_ENTRY
    };
    Machine::load(bytes, profile)
}

pub fn picture(m: &Machine) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut enc = png::Encoder::new(&mut bytes, 160, 144);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header()?;
    writer.write_image_data(m.pixels().ok_or("no completed frame")?)?;
    writer.finish()?;
    Ok(bytes)
}

fn field(v: &Value, key: &str, max: u64) -> Result<u16> {
    Ok(v[key]
        .as_u64()
        .filter(|&n| n <= max)
        .ok_or_else(|| format!("invalid {key}"))? as u16)
}
fn state(m: &Machine, layout: &Value) -> Result<Value> {
    let base = field(layout, "address", 0xcfff)?;
    let stride = field(layout, "slot_size", 255)?;
    if base < 0xc000 || base + 2 * stride >= 0xd000 || stride == 0 {
        return Err("invalid inspection address".into());
    }
    let slot = m.peek(base);
    if !matches!(slot, 0xa0 | 0xa1) {
        return Ok(Value::Null);
    }
    let start = base + 1 + u16::from(slot & 1) * stride;
    let mut values = json!({});
    for f in layout["fields"].as_array().ok_or("missing field list")? {
        let name = f["name"].as_str().ok_or("invalid field")?;
        let offset = field(f, "offset", u64::from(stride - 1))?;
        let a = start + offset;
        let b = m.peek(a);
        values[name] = match f["type"].as_str() {
            Some("bool") if b < 2 => json!(b == 1),
            Some("u8") => json!(b),
            Some("u16le") if offset + 1 < stride => json!(u16::from_le_bytes([b, m.peek(a + 1)])),
            _ => return Err("invalid inspection field".into()),
        };
    }
    Ok(values)
}

fn tick(m: &mut Machine, mask: u8) -> Result<u64> {
    let before = m.cycles();
    m.advance(mask, FRAME_CYCLES * 240, || false)
        .map_err(|e| format!("emulation stopped: {e:?}"))?;
    m.discard_audio();
    Ok(m.cycles() - before)
}

// Match the scenario clock used by rgb test. During a room change a
// whole tick can elapse without the LCD producing another picture.
fn replay_tick(m: &mut Machine, mask: u8) -> Result<u64> {
    let start = m.cycles();
    match m.advance(mask, FRAME_CYCLES, || false) {
        Ok(_) => {}
        Err(e) if e.reason == rgb_emulator::StopReason::NoCompletedFrame => {}
        Err(e) => return Err(format!("emulation stopped: {e:?}").into()),
    }
    m.discard_audio();
    Ok(m.cycles() - start)
}

#[derive(Default)]
pub struct Budget {
    sprites: usize,
    line: u8,
    peak: Option<Value>,
    tiles: Option<usize>,
    longest: u64,
    stretched: u32,
    stack_low: Option<u16>,
}
impl Budget {
    // Only Y matters to the hardware's ten-object selection. Keep horizontally
    // clipped sprites and retain the first tie so replays give a stable answer.
    fn oam(&mut self, slots: &[[u8; 3]; 40], height: usize, frame: u64) {
        let mut lines = [0u8; 144];
        let mut visible = 0;
        for &[y, _, _] in slots {
            let y = usize::from(y);
            if y < 160 && y + height > 16 {
                visible += 1;
                for n in &mut lines[y.saturating_sub(16)..(y + height - 16).min(144)] {
                    *n += 1;
                }
            }
        }
        self.sprites = self.sprites.max(visible);
        let count = *lines.iter().max().unwrap();
        if count > self.line {
            let line = lines.iter().position(|&n| n == count).unwrap();
            let contributors: Vec<_> = slots
                .iter()
                .enumerate()
                .filter_map(|(slot, &[y, x, tile])| {
                    let y = usize::from(y);
                    (y <= line + 16 && y + height > line + 16).then(|| {
                        json!({
                            "slot":slot, "x":i16::from(x)-8, "y":y as i16-16, "tile":tile
                        })
                    })
                })
                .collect();
            self.line = count;
            self.peak = Some(
                json!({"scanline":line,"frame":frame,"contributors":contributors,"height":height}),
            );
        }
    }
    pub fn sample(&mut self, m: &Machine, elapsed: u64) {
        let lcd = m.peek(0xff40);
        if lcd & 0x80 != 0 {
            if lcd & 2 != 0 {
                let slots = std::array::from_fn(|slot| {
                    let a = 0xfe00 + slot as u16 * 4;
                    [m.peek(a), m.peek(a + 1), m.peek(a + 2)]
                });
                self.oam(&slots, if lcd & 4 == 0 { 8 } else { 16 }, m.frames());
            }
            if lcd & 1 != 0 {
                // Unique indices referenced by the selected 32x32 background map.
                // This excludes the window, object tiles and unused VRAM.
                let base = if lcd & 8 == 0 { 0x9800 } else { 0x9c00 };
                let mut used = [false; 256];
                for a in base..base + 1024 {
                    used[usize::from(m.peek(a))] = true;
                }
                let count = used.iter().filter(|&&b| b).count();
                self.tiles = Some(self.tiles.unwrap_or(0).max(count));
            }
        }
        self.longest = self.longest.max(elapsed);
        self.stretched += u32::from(elapsed > FRAME_CYCLES);
        let sp = m.registers().sp;
        self.stack_low = Some(self.stack_low.map_or(sp, |s| s.min(sp)));
    }
    pub fn report(&self) -> Value {
        json!({"sprites":self.sprites,"sprites_max":40,"line":self.line,"line_max":10,
            "peak":self.peak,"background_indices":self.tiles,
            "longest":self.longest,"normal":FRAME_CYCLES,"stretched":self.stretched,
            "sampled_min_sp":self.stack_low})
    }
}

#[test]
fn crowded_scanline() {
    for n in [10, 11, 10] {
        let mut budget = Budget::default();
        let mut slots = [[0; 3]; 40];
        for (i, actor) in slots[..n].iter_mut().enumerate() {
            *actor = [56, i as u8 * 8, 32 + i as u8];
        }
        slots[39] = [48, 24, 88];
        budget.oam(&slots, 8, 23);
        let report = budget.report();
        assert_eq!(report["line"], n);
        assert_eq!(report["peak"]["scanline"], 40);
        assert_eq!(report["peak"]["contributors"].as_array().unwrap().len(), n);
        assert_eq!(report["peak"]["contributors"][0]["x"], -8);
        budget.oam(&slots, 16, 24);
        assert_eq!(budget.report()["line"], n + 1);
    }
}

// Read only the allocated ELF32 sections emitted by the pinned linker. Linked
// extent includes gaps and vectors. It does not charge the padded cartridge bank.
pub fn sections(bytes: &[u8]) -> Result<Value> {
    let u16at = |i: usize| -> Result<usize> {
        Ok(u16::from_le_bytes(bytes.get(i..i + 2).ok_or("short ELF")?.try_into()?) as usize)
    };
    let u32at = |i: usize| -> Result<usize> {
        Ok(u32::from_le_bytes(bytes.get(i..i + 4).ok_or("short ELF")?.try_into()?) as usize)
    };
    if !bytes.starts_with(b"\x7fELF\x01\x01") || u16at(46)? != 40 {
        return Err("expected ELF32 little endian".into());
    }
    let mut rom = 0;
    let mut ram = 0;
    let mut banks = Vec::new();
    let count = u16at(48)?;
    let names = u16at(50)?;
    let table = if names > 0 && names < count {
        let section = u32at(32)? + names * 40;
        let start = u32at(section + 16)?;
        bytes
            .get(start..start + u32at(section + 20)?)
            .ok_or("short ELF name table")?
    } else {
        &[]
    };
    for n in 0..count {
        let i = u32at(32)? + 40 * n;
        if u32at(i + 8)? & 2 == 0 {
            continue;
        }
        let a = u32at(i + 12)?;
        let len = u32at(i + 20)?;
        if a < 0x4000 {
            rom = rom.max(a + len);
        }
        if a == 0x4000 && !table.is_empty() {
            let label = table
                .get(u32at(i)?..)
                .ok_or("invalid bank name")?
                .split(|b| *b == 0)
                .next()
                .unwrap_or_default();
            if let Some(index) = std::str::from_utf8(label)?
                .strip_prefix(".bank")
                .and_then(|n| n.parse::<u16>().ok())
            {
                banks.push(json!({"index":index,"used":len}));
            }
        }
        if (0xc000..0xe000).contains(&a) {
            ram += len;
        }
    }
    if rom == 0 {
        return Err("missing ROM section".into());
    }
    Ok(
        json!({"studio_version":1,"banks":banks,"rom":rom,"fixed_max":16384,"static_wram":ram,"wram_max":8192}),
    )
}

pub fn stats(path: &Path, frames: u16) -> Result<Value> {
    if !(1..=3600).contains(&frames) {
        return Err("expected 1..3600 frames".into());
    }
    let rom = fs::read(path)?;
    let sha = rgb_rom::digest(&rom);
    let mut m = machine(rom)?;
    let mut budget = Budget::default();
    let mut report = sections(&fs::read(path.with_extension("elf"))?)?;
    for _ in 0..2 {
        tick(&mut m, 0)?;
    }
    for _ in 0..frames {
        let elapsed = tick(&mut m, 0)?;
        budget.sample(&m, elapsed);
    }
    report["sample"] = budget.report();
    report["frames"] = frames.into();
    report["rom_sha256"] = sha.into();
    report["first_frame"] = 3.into();
    report["mode"] = "preview".into();
    report["route"] = "idle".into();
    report["cartridge"] = fs::metadata(path)?.len().into();
    report["sram"] = m.save_ram().map_or(0, |s| s.len()).into();
    Ok(report)
}

pub struct Debugger {
    m: Machine,
    layout: Value,
    frame: u64,
    recording: bool,
    budget: Budget,
}
impl Debugger {
    pub fn new(path: &Path, recording: bool) -> Result<Self> {
        let data = fs::read(path)?;
        let layout: Value =
            serde_json::from_slice(&fs::read(path.with_extension("inspect.json"))?)?;
        if layout["rom_sha256"] != rgb_rom::digest(&data) || layout["version"] != 1 {
            return Err("wrong inspection descriptor".into());
        }
        let mut m = machine(data)?;
        for _ in 0..600 {
            tick(&mut m, 0)?;
            if !state(&m, &layout)?.is_null() {
                break;
            }
        }
        if state(&m, &layout)?.is_null() {
            return Err("no inspection data after startup".into());
        }

        Ok(Self {
            m,
            layout,
            frame: 0,
            recording,
            budget: Budget::default(),
        })
    }
    pub fn advance(&mut self, q: &Value) -> Result<(Value, Vec<u8>)> {
        let Self {
            m,
            layout,
            frame,
            recording,
            budget,
        } = self;
        let count = field(q, "frames", 120)?;
        let mask = field(q, "mask", 255)? as u8;
        let addr = field(q, "address", 0xffc0)?;
        let mut stopped = false;
        let before = *frame;
        for _ in 0..count {
            *frame += 1;
            let elapsed = if *recording {
                replay_tick(m, mask)?
            } else {
                tick(m, mask)?
            };
            budget.sample(m, elapsed);
            if let Some(key) = q["field"]
                .as_str()
                .filter(|key| !*recording && !key.is_empty())
            {
                let current = state(m, layout)?;
                if !current[key].is_null() && current[key] == q["value"] {
                    stopped = true;
                    break;
                }
            }
        }
        let regs = m.registers();
        let image = picture(m)?;
        let meta = json!({"frame":frame,"advanced":*frame-before,"stopped":stopped,
            "state":state(m,layout)?,"memory":(0..64).map(|i|m.peek(addr+i)).collect::<Vec<_>>(),
            "registers":{"PC":regs.pc,"SP":regs.sp,"A":regs.a,"F":regs.f,"BC":regs.bc,"DE":regs.de,"HL":regs.hl},
            "sample":budget.report(),"size":image.len()});

        Ok((meta, image))
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn count_allocated_sections_and_reject_truncation() {
        let mut elf = vec![0u8; 52 + 3 * 40];
        elf[..6].copy_from_slice(b"\x7fELF\x01\x01");
        elf[32] = 52;
        elf[46] = 40;
        elf[48] = 3;
        for (index, (address, size)) in [(0x150u32, 400u32), (0xc000, 16), (0xc010, 256)]
            .iter()
            .enumerate()
        {
            let offset = 52 + index * 40;
            elf[offset + 8] = if index == 2 { 0 } else { 2 };
            elf[offset + 12..offset + 16].copy_from_slice(&address.to_le_bytes());
            elf[offset + 20..offset + 24].copy_from_slice(&size.to_le_bytes());
        }
        let report = sections(&elf).unwrap();
        assert_eq!(report["rom"], 0x150 + 400);
        assert_eq!(report["static_wram"], 16);
        assert!(sections(&elf[..96]).is_err());
        assert!(sections(b"").is_err());
    }

    #[test]
    fn input_bounds() {
        assert_eq!(
            field(&json!({"address":65472}), "address", 0xffc0).unwrap(),
            0xffc0
        );
        for v in [json!(65473), json!(-1), json!(true), json!(null)] {
            assert!(field(&json!({"address":v}), "address", 0xffc0).is_err());
        }
    }
}

#[cfg(test)]
mod route {
    use super::*;
    use std::io;
    fn pixels(path: &Path) -> Result<Vec<u8>> {
        let mut reader = png::Decoder::new(io::Cursor::new(fs::read(path)?)).read_info()?;
        let mut out = vec![0; 160 * 144 * 3];
        let image = reader.next_frame(&mut out)?;
        assert_eq!(
            (image.width, image.height, image.color_type),
            (160, 144, png::ColorType::Rgb)
        );
        Ok(out)
    }

    fn buttons(step: &Value) -> u8 {
        let mut mask = 0u8;
        for key in step["buttons"].as_array().into_iter().flatten() {
            let bit = ["right", "left", "up", "down", "a", "b", "select", "start"]
                .iter()
                .position(|s| key == s)
                .unwrap();
            mask |= 1 << bit;
        }
        mask
    }

    struct Game {
        inspected: Machine,
        production: Machine,
        layout: Value,
    }

    impl Game {
        fn load(base: &Path) -> Result<Self> {
            let release = base.join("target/cartridge");
            let receipt: Value = serde_json::from_slice(&fs::read(release.join("build.json"))?)?;
            let name = receipt["file"].as_str().ok_or("missing cartridge")?;
            let rom = base.join("target/inspection").join(name);
            let layout: Value =
                serde_json::from_slice(&fs::read(rom.with_extension("inspect.json"))?)?;
            let bytes = fs::read(rom)?;
            let published = fs::read(release.join(name))?;
            assert_eq!(layout["rom_sha256"], rgb_rom::digest(&bytes));
            assert_eq!(receipt["rom_sha256"], rgb_rom::digest(&published));
            let mut game = Self {
                inspected: machine(bytes)?,
                production: machine(published)?,
                layout,
            };
            game.boot()?;
            Ok(game)
        }

        fn boot(&mut self) -> Result<()> {
            for _ in 0..600 {
                tick(&mut self.inspected, 0)?;
                tick(&mut self.production, 0)?;
                if !state(&self.inspected, &self.layout)?.is_null() {
                    return Ok(());
                }
            }
            Err("missing startup frame".into())
        }

        fn play(&mut self, mask: u8) -> Result<Value> {
            replay_tick(&mut self.inspected, mask)?;
            replay_tick(&mut self.production, mask)?;
            state(&self.inspected, &self.layout)
        }
    }

    #[test]
    #[ignore = "requires a pre-audio production ROM and its audio-enabled successor"]
    fn legacy_audio_save() -> Result<()> {
        let mut old = machine(fs::read(std::env::var("RGB_LEGACY_ROM")?)?)?;
        for _ in 0..90 {
            replay_tick(&mut old, 0)?;
        }
        for _ in 0..15 {
            for mask in [1, 1, 1, 1, 0, 0, 0, 0] {
                replay_tick(&mut old, mask)?;
            }
        }
        for (buttons, frames) in [(16, 4), (0, 50), (64, 4), (0, 30)] {
            for _ in 0..frames {
                replay_tick(&mut old, buttons)?;
            }
        }
        let ram = old.save_ram().ok_or("missing legacy RAM")?;
        let base = std::path::PathBuf::from(std::env::var("RGB_OBJECTS_TEST")?);
        let mut game = Game::load(&base)?;
        for m in [&mut game.inspected, &mut game.production] {
            m.reset();
            m.import_save_ram(ram)?;
        }
        game.boot()?;
        let restored = state(&game.inspected, &game.layout)?;
        assert_eq!(restored["room_id"], 1);
        assert_eq!(restored["column"], 2);
        assert_eq!(restored["audio_update"], 0);
        assert_eq!(restored["audio_effect"], 0);
        assert!(restored["audio_track"].as_u64().unwrap() > 0);
        for m in [&game.inspected, &game.production] {
            assert_eq!(m.save_ram(), Some(ram));
        }
        Ok(())
    }

    // Tests an installed, edited Objects starter. Keep the production ROM in
    // the loop so inspection-only code cannot mask a tile or save regression.
    #[test]
    #[ignore = "tools/studio/scenarios.py supplies the edited two-room cartridge"]
    fn linked_cells() -> Result<()> {
        let base = std::path::PathBuf::from(std::env::var("RGB_OBJECTS_TEST")?);
        let mut game = Game::load(&base)?;
        let steps: Vec<Value> = serde_json::from_slice(&fs::read(base.join("tests/cells.json"))?)?;
        let mut seen = vec![];
        for step in steps {
            for _ in 0..field(&step, "frames", 3600)? {
                game.play(buttons(&step))?;
            }
            if let Some(label) = step["screenshot"].as_str() {
                let external = pixels(&base.join(format!("target/tests/cells/{label}.png")))?;
                assert!(game.production.pixels() == Some(&external));
                assert!(game.inspected.pixels() == Some(&external));
                let message = match label {
                    "cell" => "CELL FOUND",
                    "backup" => "BACKUP CELL",
                    _ => return Err("unexpected capture".into()),
                };
                for m in [&game.production, &game.inspected] {
                    let map = if m.peek(0xff40) & 8 == 0 {
                        0x9800
                    } else {
                        0x9c00
                    };
                    for (i, c) in message.chars().enumerate() {
                        let index = 40 + " ABCDEFGHIJKLMNOPQRSTUVWXYZ.!?-:".find(c).unwrap() as u8;
                        assert_eq!(
                            m.peek(map + 14 * 32 + 2 + i as u16),
                            index,
                            "{label} letter {i}"
                        );
                    }
                    // A second pickup linked to the same lamp must remain visible.
                    assert_eq!(m.peek(map + 9 * 32 + 6), 13);
                }
                seen.push(label.to_owned());
            }
        }
        assert_eq!(seen, ["cell", "backup"]);
        let ram = game.inspected.save_ram().ok_or("missing battery")?.to_vec();
        assert_eq!(game.production.save_ram(), Some(ram.as_slice()));
        for m in [&mut game.inspected, &mut game.production] {
            m.reset();
            m.import_save_ram(&ram)?;
        }
        game.boot()?;
        let restored = state(&game.inspected, &game.layout)?;
        assert_eq!(restored["room_id"], 1);
        assert_eq!(restored["column"], 6);
        assert_eq!(restored["power"], 1);
        Ok(())
    }

    #[test]
    #[ignore = "tools/studio/scenarios.py supplies scrolling rooms and a battery checkpoint"]
    fn scrolling_checkpoint() -> Result<()> {
        let base = std::path::PathBuf::from(std::env::var("RGB_OBJECTS_TEST")?);
        let mut game = Game::load(&base)?;
        let steps: Vec<Value> = serde_json::from_slice(&fs::read(base.join("tests/scroll.json"))?)?;
        let mut observed = vec![];
        for step in steps {
            for _ in 0..field(&step, "frames", 3600)? {
                game.play(buttons(&step))?;
            }
            let Some(label) = step["screenshot"].as_str() else {
                continue;
            };
            let origin = match label {
                "start" | "back" => (0, 0),
                "east" => (96, 0),
                "corner" | "message" | "cleared" => (96, 112),
                "tower" => (0, 80),
                "bridge" => (80, 0),
                _ => return Err("unexpected capture".into()),
            };
            for m in [&game.inspected, &game.production] {
                assert_eq!((m.peek(0xff43), m.peek(0xff42)), origin, "{label}");
                if label == "message" || label == "cleared" {
                    for (i, c) in "CORNER".chars().enumerate() {
                        let index = if label == "cleared" {
                            0
                        } else {
                            40 + " ABCDEFGHIJKLMNOPQRSTUVWXYZ.!?-:".find(c).unwrap() as u8
                        };
                        assert_eq!(
                            m.peek(0x9800 + 28 * 32 + 14 + i as u16),
                            index,
                            "{label} letter {i}"
                        );
                    }
                }
            }
            observed.push(label.to_owned());
        }
        assert_eq!(
            observed,
            ["start", "east", "corner", "message", "cleared", "tower", "bridge", "back"]
        );
        let ram = game.inspected.save_ram().ok_or("missing battery")?.to_vec();
        assert_eq!(game.production.save_ram(), Some(ram.as_slice()));
        for m in [&mut game.inspected, &mut game.production] {
            m.reset();
            m.import_save_ram(&ram)?;
        }
        game.boot()?;
        let restored = state(&game.inspected, &game.layout)?;
        assert_eq!(restored["room_id"], 2);
        assert_eq!(restored["column"], 30);
        assert_eq!(restored["row"], 30);
        for m in [&game.inspected, &game.production] {
            assert_eq!((m.peek(0xff43), m.peek(0xff42)), (96, 112));
        }
        Ok(())
    }

    // A matching pair of emulators alone cannot detect the same rule bug in both.
    #[test]
    #[ignore = "requires two built relay projects with release and inspection cartridges"]
    fn rule_parity() -> Result<()> {
        let reference = std::path::PathBuf::from(std::env::var("RGB_RELAY_TEST")?);
        let candidate = std::path::PathBuf::from(std::env::var("RGB_RULES_TEST")?);
        let mut hit = false;
        for case in ["route", "smoke", "contact"] {
            let file = if case == "contact" { "route" } else { case };
            let path = format!("tests/{file}.json");
            let script = fs::read(reference.join(&path))?;
            assert_eq!(script, fs::read(candidate.join(&path))?);
            let mut steps: Vec<Value> = serde_json::from_slice(&script)?;
            if case == "contact" {
                // Enter Intake, approach the sentry from below and interact
                // while stepping onto its current cell. Then test reset priority.
                steps.truncate(12);
                steps.extend([
                    json!({"frames":12,"buttons":["down"]}),
                    json!({"frames":4}),
                    json!({"frames":28,"buttons":["right"]}),
                    json!({"frames":1,"buttons":["right","a"]}),
                    json!({"frames":30}),
                    json!({"frames":4,"buttons":["a","b","select","start"]}),
                    json!({"frames":30}),
                ]);
            }
            let mut left = Game::load(&reference)?;
            let mut right = Game::load(&candidate)?;
            let mut elapsed = 0;
            for (step_index, step) in steps.iter().enumerate() {
                let mask = buttons(step);
                for _ in 0..field(step, "frames", 3600)? {
                    elapsed += 1;
                    let a = left.play(mask)?;
                    let b = right.play(mask)?;
                    assert_eq!(a, b, "{case} step {} tick {elapsed}", step_index + 1);
                    if case == "contact" && a["hits"] == 1 {
                        hit = true;
                    }
                    for (label, x, y) in [
                        ("inspected", &left.inspected, &right.inspected),
                        ("release", &left.production, &right.production),
                    ] {
                        assert_eq!(x.frames(), y.frames(), "{case} {label} tick {elapsed}");
                        assert!(
                            x.pixels() == y.pixels(),
                            "{case} {label} picture tick {elapsed}"
                        );
                    }
                }
            }
            assert_eq!(left.inspected.save_ram(), right.inspected.save_ram());
            assert_eq!(left.production.save_ram(), right.production.save_ram());
            eprintln!("{case}: {elapsed} matching ticks");
        }
        assert!(hit, "collision case did not reach the sentry");
        Ok(())
    }

    // Called by the disposable installed-project test after independent PyBoy replay.
    #[test]
    #[ignore = "tools/test_studio.py supplies both builds and the external captures"]
    fn beacon_shift() -> Result<()> {
        let base = std::path::PathBuf::from(std::env::var("RGB_RELAY_TEST")?);
        let mut game = Game::load(&base)?;
        let Game {
            inspected,
            production,
            ..
        } = &mut game;
        for _ in 0..6 {
            replay_tick(inspected, 0)?;
            replay_tick(production, 0)?;
        }
        let dock = pixels(&base.join("tests/golden/dock.png"))?;
        assert!(
            inspected.pixels() == Some(&dock) && production.pixels() == Some(&dock),
            "dock"
        );
        inspected.reset();
        production.reset();
        game.boot()?;
        let Game {
            inspected,
            production,
            layout,
        } = &mut game;
        let route: Vec<Value> = serde_json::from_slice(&fs::read(base.join("tests/route.json"))?)?;
        let mut visited = 1u16;
        let mut win = false;
        let mut count = 0;
        for (index, step) in route.iter().enumerate() {
            let mask = buttons(step);
            for _ in 0..field(step, "frames", 3600)? {
                replay_tick(inspected, mask)?;
                replay_tick(production, mask)?;
                count += 1;
            }
            let actual = state(inspected, layout)?;
            for (name, value) in step["expect"].as_object().into_iter().flatten() {
                assert_eq!(&actual[name], value, "step {} field {name}", index + 1);
            }
            if let Some(id) = actual["room_id"].as_u64() {
                visited |= 1 << id;
            }
            win |= actual["won"] == true;
            if let Some(label) = step["screenshot"].as_str() {
                let external =
                    pixels(&base.join("target/tests/route").join(format!("{label}.png")))?;
                assert!(
                    inspected.pixels() == Some(&external),
                    "inspected {label} on tick {count}"
                );
                assert!(
                    production.pixels() == Some(&external),
                    "production {label} on tick {count}"
                );
            }
        }
        assert_eq!((visited, win, count), (0x3ff, true, 2982));

        checkpoint(game)
    }

    #[test]
    #[ignore = "tools/test_studio.py moves Intake to the final room before this test"]
    fn moved_intake() -> Result<()> {
        let base = std::path::PathBuf::from(std::env::var("RGB_RELAY_TEST")?);
        let records = fs::read(base.join("assets/objects.bin"))?;
        assert_eq!(records[3 + 9 * 82 + 11], 1);
        checkpoint(Game::load(&base)?)
    }

    fn checkpoint(mut game: Game) -> Result<()> {
        let Game {
            inspected,
            production,
            ..
        } = &mut game;
        // Boot a real v1 checkpoint with a now-blocked coordinate. Restore
        // progress at Intake's spawn, then upgrade only on explicit Select.
        let mut ram = [0xffu8; 8192];
        ram[..9].copy_from_slice(&[0xb6, 1, 0, 1, 0, 0, 5, 3, 7]);
        ram[9] = ram[1..9]
            .iter()
            .fold(0x73u8, |sum, b| sum.rotate_left(1).wrapping_add(*b));
        inspected.reset();
        inspected.import_save_ram(&ram)?;
        production.reset();
        game.boot()?;
        let Game {
            inspected, layout, ..
        } = &mut game;
        let restored = state(inspected, layout)?;
        assert_eq!(restored["room_id"], 1);
        assert_eq!(restored["hits"], 7);
        assert_eq!(restored["power"], 5);
        assert_eq!(restored["column"], 2);
        assert_eq!(restored["row"], 9);
        assert_eq!(inspected.save_ram().unwrap(), ram);
        for _ in 0..6 {
            replay_tick(inspected, 1 << 6)?;
        }
        let saved = inspected.save_ram().unwrap();
        assert_eq!(&saved[..10], &ram[..10]);
        assert_eq!(&saved[16..20], &[0xb6, 2, 1, 1]);
        let upgraded = saved.to_vec();
        inspected.reset();
        inspected.import_save_ram(&upgraded)?;
        game.production.reset();
        game.boot()?;
        let reopened = state(&game.inspected, &game.layout)?;
        for key in ["room_id", "power", "hits", "column", "row"] {
            assert_eq!(reopened[key], restored[key], "v2 reopen: {key}");
        }
        assert_eq!(game.inspected.save_ram().unwrap(), upgraded);
        Ok(())
    }
}
