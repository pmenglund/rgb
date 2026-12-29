// SPDX-License-Identifier: MIT
use crate::{common::*, project, toolchain};
use anyhow::{bail, ensure, Context, Result};
use rgb_emulator::{Machine, FRAME_CYCLES};
use rgb_rom::digest;
pub use rgb_studio::machine;
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    fs,
    io::Cursor,
    path::{Path, PathBuf},
    process::Command,
};

pub fn tick(m: &mut Machine, buttons: u8) -> Result<()> {
    // A room load can turn the display off. Account for elapsed frame periods
    // separately from completed pictures, just as the external replay does.
    match m.advance(buttons, FRAME_CYCLES, || false) {
        Ok(_) => Ok(()),
        Err(e) if e.reason == rgb_emulator::StopReason::NoCompletedFrame => Ok(()),
        Err(e) => bail!("emulator stopped: {e:?}"),
    }
}
pub struct Layout {
    base: u16,
    stride: u16,
    fields: Vec<(String, String, u16)>,
    sha: String,
}
impl Layout {
    pub fn load(path: &Path, rom: &[u8]) -> Result<Self> {
        let l = json_file(path.with_extension("inspect.json"), 1048576)?;
        let sha = digest(rom);
        ensure!(
            l["rom_sha256"] == sha && l["version"] == 1,
            "wrong inspection ROM or layout"
        );
        let stride = serde_json::from_value::<u16>(l["slot_size"].clone())?;
        let base = serde_json::from_value::<u16>(l["address"].clone())?;
        ensure!(
            (1..=255).contains(&stride) && (0xc000..=0xd000 - 1 - 2 * stride).contains(&base),
            "invalid inspection storage"
        );
        let mut names = HashSet::new();
        let mut fields = vec![];
        for f in l["fields"].as_array().context("missing fields")? {
            let name = f["name"].as_str().context("missing field name")?;
            let kind = f["type"].as_str().context("missing type")?;
            let off = serde_json::from_value::<u16>(f["offset"].clone())?;
            ensure!(
                !name.is_empty()
                    && !name.as_bytes()[0].is_ascii_digit()
                    && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                    && names.insert(name)
                    && matches!(kind, "u8" | "u16le" | "bool")
                    && off < stride - u16::from(kind == "u16le"),
                "invalid inspection field"
            );
            fields.push((name.into(), kind.into(), off));
        }
        Ok(Self {
            base,
            stride,
            fields,
            sha,
        })
    }
    pub fn state(&self, m: &Machine, frame: u64) -> Result<Option<Value>> {
        let s = m.peek(self.base);
        if !matches!(s, 0xa0 | 0xa1) {
            return Ok(None);
        }
        let addr = self.base + 1 + u16::from(s & 1) * self.stride;
        let mut values = json!({});
        for (key, kind, off) in &self.fields {
            let a = addr + off;
            let b = m.peek(a);
            values[key] = match kind.as_str() {
                "bool" => {
                    ensure!(b <= 1, "invalid Boolean in published state");
                    (b == 1).into()
                }
                "u16le" => u16::from_le_bytes([b, m.peek(a + 1)]).into(),
                _ => b.into(),
            };
        }
        Ok(Some(
            json!({"rom_sha256":self.sha,"emulator_frame":frame,"state":values}),
        ))
    }
}
fn buttons(step: &Value) -> Result<u8> {
    let mut mask = 0;
    if let Some(v) = step.get("buttons") {
        for key in v.as_array().context("expected buttons array")? {
            let n = ["right", "left", "up", "down", "a", "b", "select", "start"]
                .iter()
                .position(|s| key == *s)
                .context("invalid button")?;
            ensure!(mask & (1 << n) == 0, "duplicate button");
            mask |= 1 << n;
        }
    }
    Ok(mask)
}
fn validate(steps: &[Value]) -> Result<()> {
    ensure!((1..=1000).contains(&steps.len()), "expected 1..1000 steps");
    let mut names = HashSet::from(["failure".into(), "diff".into()]);
    let (mut total, mut asserts) = (0, 0);
    for (i, s) in steps.iter().enumerate() {
        ensure!(
            s.as_object().is_some_and(|o| o.keys().all(|k| matches!(
                k.as_str(),
                "frames" | "buttons" | "expect" | "screenshot" | "expect_screenshot"
            ))),
            "unknown field at step {}",
            i + 1
        );
        let frames = s["frames"].as_u64().context("missing frames")?;
        ensure!((1..=3600).contains(&frames), "expected 1..3600 frames");
        total += frames;
        buttons(s)?;
        if let Some(v) = s.get("expect") {
            let obj = v.as_object().context("expected state object")?;
            ensure!(
                obj.values()
                    .all(|v| v.is_boolean() || v.is_i64() || v.is_u64()),
                "expected integer or Boolean fields"
            );
            asserts += obj.len()
        }
        for k in ["screenshot", "expect_screenshot"] {
            if let Some(v) = s.get(k) {
                let name = v.as_str().context("expected screenshot name")?;
                ensure!(simple(name, 64), "invalid screenshot name");
                if k == "screenshot" {
                    ensure!(
                        names.insert(name.to_ascii_lowercase()),
                        "duplicate or reserved screenshot"
                    )
                } else {
                    asserts += 1
                }
            }
        }
    }
    ensure!(
        total <= 36000 && asserts > 0,
        "expected at least one assertion and at most 36000 frames"
    );
    Ok(())
}
pub fn png(path: &Path, pixels: &[u8], record: Option<&Value>) -> Result<()> {
    ensure!(!path.is_symlink(), "refusing symlinked screenshot");
    let mut f = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    let mut encoder = png::Encoder::new(&mut f, 160, 144);
    encoder.set_color(png::ColorType::Rgb);
    if let Some(v) = record {
        encoder.add_text_chunk("rgb.inspect".into(), v.to_string())?;
    }
    encoder.write_header()?.write_image_data(pixels)?;
    f.persist(path)?;
    Ok(())
}
fn pixels(path: &Path) -> Result<(Vec<u8>, Option<Value>)> {
    let mut dec = png::Decoder::new(Cursor::new(read(path, 1048576)?));
    dec.set_limits(png::Limits { bytes: 1048576 });
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let mut r = dec.read_info()?;
    ensure!(
        r.info().size() == (160, 144) && r.info().animation_control.is_none(),
        "expected static 160x144 PNG"
    );
    let mut buf = vec![0; 160 * 144 * 4];
    let frame = r.next_frame(&mut buf)?;
    r.finish()?;
    let record = r
        .info()
        .uncompressed_latin1_text
        .iter()
        .find(|t| t.keyword == "rgb.inspect")
        .map(|t| parse(t.text.as_bytes()))
        .transpose()?;
    let mut rgb = vec![];
    for p in buf[..frame.buffer_size()].chunks_exact(frame.color_type.samples()) {
        match p {
            [g] | [g, 255] => rgb.extend([*g; 3]),
            [r, g, b] | [r, g, b, 255] => rgb.extend([*r, *g, *b]),
            _ => bail!("expected opaque reference"),
        }
    }
    Ok((rgb, record))
}
fn compare_pixels(folder: &Path, expected: &[u8], actual: &[u8]) -> Result<()> {
    let mut diff = Vec::new();
    let mut first = None;
    let mut count = 0;
    for (i, (a, b)) in actual
        .as_chunks::<3>()
        .0
        .iter()
        .zip(expected.as_chunks::<3>().0.iter())
        .enumerate()
    {
        if a != b {
            first.get_or_insert(i);
            count += 1;
            diff.extend([255, 0, 64])
        } else {
            diff.extend(b.iter().map(|v| v / 3))
        }
    }
    if let Some(i) = first {
        let p = folder.join("diff.png");
        png(&p, &diff, None)?;
        bail!(
            "{count} pixels differ, first at ({}, {}), diff {}",
            i % 160,
            i / 160,
            p.display()
        )
    }
    Ok(())
}
fn checkpoint(s: &Value) -> bool {
    s["expect"].as_object().is_some_and(|o| !o.is_empty())
        || s.get("screenshot").is_some()
        || s.get("expect_screenshot").is_some()
}
fn oracle(rom: &Path, scripts: &[PathBuf]) -> Result<()> {
    toolchain::pyboy(&root()?)?;
    run(Command::new(toolchain::python()?)
        .args(["-B", "tools/game_test.py"])
        .arg(rom)
        .args(scripts))
}
fn compare_run(rom: &Path, steps: &[Value]) -> Result<tempfile::TempDir> {
    // Request one independent capture per observation, leaving the source
    // scenarios, expected fields and golden references intact.
    let dir = tempfile::Builder::new()
        .prefix("oracle-")
        .tempdir_in("target/tests")?;
    let mut oracle_steps = steps.to_vec();
    for (i, s) in oracle_steps.iter_mut().enumerate() {
        if checkpoint(s) {
            s["screenshot"] = format!("step-{i}").into()
        }
    }
    let script = dir
        .path()
        .join(dir.path().file_name().unwrap())
        .with_extension("json");
    fs::write(&script, serde_json::to_vec(&oracle_steps)?)?;
    if let Err(e) = oracle(rom, &[script]) {
        let failed = dir.keep();
        return Err(e).with_context(|| format!("PyBoy evidence at {}", failed.display()));
    }
    Ok(dir)
}
fn play(
    steps: &[Value],
    folder: &Path,
    rom: &[u8],
    layout: &Layout,
    oracle: Option<&Path>,
    mut report: Value,
) -> Result<Value> {
    let mut gb = machine(rom.to_vec())?;
    let mut frame = 0;
    while frame < 600 {
        tick(&mut gb, 0)?;
        frame += 1;
        if layout.state(&gb, frame)?.is_some() {
            break;
        }
    }
    let white = vec![255; 160 * 144 * 3];
    let failure = folder.join("failure.png");
    if layout.state(&gb, frame)?.is_none() {
        png(&failure, gb.pixels().unwrap_or(&white), None)?;
        bail!("no inspected state after boot, see {}", failure.display())
    }
    let start = frame;
    let mut last = gb.cycles();
    let mut missed = 0;
    let mut budget = rgb_studio::Budget::default();
    // Fixed storage, even on maximum-length scenarios. Drain once per
    // frame so activity is measured without accumulating a recording.
    gb.discard_audio();
    let mut pcm = [0i16; 2048];
    let mut peak = 0;
    let mut audible = 0;
    let mut voices = 0;
    for (i, s) in steps.iter().enumerate() {
        let mask = buttons(s)?;
        for _ in 0..s["frames"].as_u64().unwrap() {
            let count = gb.frames();
            tick(&mut gb, mask)?;
            let n = gb.drain_audio(&mut pcm);
            let level = pcm[..n].iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
            peak = peak.max(level);
            audible += u32::from(level != 0);
            voices |= gb.peek(0xff26) & 15;
            if gb.frames() == count {
                missed += 1;
            } else {
                budget.sample(&gb, gb.cycles() - last);
                last = gb.cycles();
            }
            frame += 1;
        }
        if !checkpoint(s) {
            continue;
        }
        let record = layout.state(&gb, frame)?;
        let actual = gb.pixels().unwrap_or(&white);
        let result = (|| -> Result<()> {
            let record = record.as_ref().context("missing inspected state")?;
            if let Some(expect) = s["expect"].as_object() {
                for (k, want) in expect {
                    let got = &record["state"][k];
                    ensure!(got == want, "{k} expected {want}, got {got}");
                }
            }
            if let Some(n) = s["screenshot"].as_str() {
                let p = folder.join(format!("{n}.png"));
                png(&p, actual, Some(record))?;
                eprintln!("{}", p.display());
            }
            if let Some(n) = s["expect_screenshot"].as_str() {
                ensure!(
                    !Path::new("tests").is_symlink() && !Path::new("tests/golden").is_symlink(),
                    "symlinked reference directory"
                );
                let path = PathBuf::from(format!("tests/golden/{n}.png"));
                compare_pixels(folder, &pixels(&path)?.0, actual)
                    .with_context(|| path.display().to_string())?;
            }
            if let Some(o) = oracle {
                let (expected, r) = pixels(&o.join(format!("step-{i}.png")))?;
                let r = r.context("missing PyBoy state")?;
                ensure!(
                    r["state"] == record["state"] && r["rom_sha256"] == record["rom_sha256"],
                    "PyBoy state {} differs from {}",
                    r["state"],
                    record["state"]
                );
                compare_pixels(folder, &expected, actual).context("PyBoy comparison")?;
            }
            Ok(())
        })();
        if let Err(e) = result {
            png(&failure, actual, record.as_ref())?;
            bail!(
                "step {}, frame {frame}: {e:#}, actual {}",
                i + 1,
                failure.display()
            )
        }
    }
    if gb.cycles() > last {
        // Include a trailing LCD-off interval even if the script stops mid-load.
        budget.sample(&gb, gb.cycles() - last);
    }
    if layout.fields.iter().any(|(key, _, _)| key == "audio_tick") {
        report["audio"] = json!({"peak":peak,"active_frames":audible,"channel_mask":voices});
    }
    report["sample"] = budget.report();
    report["frames"] = (frame - start).into();
    report["first_frame"] = (start + 1).into();
    report["missed"] = missed.into();
    report["rom_sha256"] = layout.sha.clone().into();
    report["cartridge"] = rom.len().into();
    report["sram"] = gb.save_ram().map_or(0, |s| s.len()).into();
    Ok(report)
}

fn check_budget(limits: &Value, report: &Value) -> Result<()> {
    let limits = limits
        .as_object()
        .filter(|m| !m.is_empty())
        .context("expected a nonempty budgets.json object")?;
    let mut failures = vec![];
    for (key, limit) in limits {
        let limit = limit
            .as_u64()
            .with_context(|| format!("invalid budget for {key}"))?;
        let value = match key.as_str() {
            "rom" | "static_wram" | "cartridge" | "missed" | "frames" => &report[key],
            "sprites" | "line" | "longest" | "stretched" | "sampled_min_sp" => {
                &report["sample"][key]
            }
            _ => bail!("unknown performance budget {key}"),
        }
        .as_u64()
        .with_context(|| format!("unavailable metric {key}"))?;
        if key == "sampled_min_sp" {
            if value < limit {
                failures.push(format!("{key} {value} below {limit}"));
            }
        } else if value > limit {
            failures.push(format!("{key} {value} exceeds {limit}"));
        }
    }
    ensure!(
        failures.is_empty(),
        "performance budget failed: {}",
        failures.join(", ")
    );
    Ok(())
}

pub fn test(scripts: Vec<PathBuf>, pyboy: bool, compare: bool) -> Result<()> {
    replay(scripts, pyboy, compare, None)
}
pub fn stats(script: PathBuf, json: bool) -> Result<()> {
    replay(vec![script], false, false, Some(json))
}
fn replay(
    mut scripts: Vec<PathBuf>,
    pyboy: bool,
    compare: bool,
    stats: Option<bool>,
) -> Result<()> {
    let path = project::build(project::Mode::Inspect)?;
    if scripts.is_empty() {
        for e in fs::read_dir("tests")? {
            let p = e?.path();
            if p.extension().is_some_and(|x| x == "json") {
                scripts.push(p)
            }
        }
        scripts.sort()
    }
    let mut names = HashSet::new();
    ensure!(!scripts.is_empty(), "no test scripts");
    for p in &scripts {
        let name = p
            .file_stem()
            .and_then(|s| s.to_str())
            .context("invalid test name")?;
        ensure!(
            simple(name, 100) && names.insert(name.to_ascii_lowercase()),
            "expected unique simple scenario names"
        )
    }
    let limits = if stats.is_none() && exists(Path::new("budgets.json"))? {
        Some(json_file("budgets.json", 16384)?)
    } else {
        None
    };
    if pyboy {
        ensure!(
            limits.is_none(),
            "budgets.json requires native replay. Use --compare to include PyBoy"
        );
        return oracle(&path, &scripts);
    }
    let elf = Path::new("target")
        .join(path.file_name().context("missing ROM name")?)
        .with_extension("elf");
    let linked =
        rgb_studio::sections(&read(elf, 16 * 1024 * 1024)?).map_err(|e| anyhow::anyhow!("{e}"))?;
    let data = read(&path, 524288)?;
    let layout = Layout::load(&path, &data)?;
    for script in scripts {
        let folder = Path::new("target/tests").join(script.file_stem().unwrap());
        ensure!(
            !folder.ancestors().any(Path::is_symlink),
            "refusing symlinked output directories"
        );
        fs::create_dir_all(&folder)?;
        for f in ["failure.png", "diff.png", "stats.json"] {
            let p = folder.join(f);
            if exists(&p)? {
                fs::remove_file(p)?
            }
        }
        let doc = json_file(&script, 1048576)?;
        let steps = doc.as_array().context("expected test steps")?;
        validate(steps)?;
        let oracle = compare.then(|| compare_run(&path, steps)).transpose()?;
        let result = play(
            steps,
            &folder,
            &data,
            &layout,
            oracle.as_ref().map(|o| o.path()),
            linked.clone(),
        )
        .with_context(|| script.display().to_string());
        if result.is_err() {
            if let Some(dir) = oracle {
                eprintln!("PyBoy evidence at {}", dir.keep().display());
            }
        }
        let mut report = result?;
        report["mode"] = "inspection".into();
        report["route"] = digest(&serde_json::to_vec(&doc)?).into();
        report["scenario"] = script
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned()
            .into();
        let output = folder.join("stats.json");
        let mut tmp = tempfile::NamedTempFile::new_in(&folder)?;
        serde_json::to_writer_pretty(&mut tmp, &report)?;
        tmp.persist(&output)?;
        if let Some(json) = stats {
            return crate::studio::display(&report, json);
        }
        if let Some(ref limits) = limits {
            check_budget(limits, &report)
                .with_context(|| format!("{} · see {}", script.display(), output.display()))?;
        }
        println!(
            "PASS {} ({} steps) · {}",
            script.display(),
            steps.len(),
            output.display()
        )
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn playback_and_recording_match_pocket_profiles() -> Result<()> {
        for (flag, color) in [(0, false), (0x80, false), (0xc0, true)] {
            let mut cart = vec![0; 32768];
            cart[0x143] = flag;
            cart[0x14d] = rgb_rom::header_sum(&cart);
            assert_eq!(machine(cart)?.is_cgb(), color, "header {flag:#x}");
        }
        Ok(())
    }

    #[test]
    fn budget_boundaries() {
        let report = json!({"static_wram":15,"missed":2,"sample":{"line":4,"longest":70225,"sampled_min_sp":57010}});
        assert!(check_budget(
            &json!({"line":4,"missed":2,"static_wram":15,"sampled_min_sp":57010}),
            &report
        )
        .is_ok());
        for invalid in [
            json!({"line":3}),
            json!({"missed":1}),
            json!({"longest":70224}),
            json!({"sampled_min_sp":57011}),
            json!({"static_wram":-1}),
            json!({"typo":0}),
            json!({}),
        ] {
            assert!(check_budget(&invalid, &report).is_err(), "{invalid}");
        }
    }
    #[test]
    fn script_limits() {
        for s in [
            json!({"frames":1}),
            json!({"frames":true,"expect":{"x":1}}),
            json!({"frames":1,"buttons":["a","a"],"expect":{"x":1}}),
            json!({"frames":1,"expect_screenshot":"../x"}),
            json!({"frames":1,"expect":{"x":0},"screenshot":"DIFF"}),
        ] {
            assert!(validate(&[s]).is_err())
        }
    }
    #[test]
    fn exact_diff() {
        let d = tempfile::tempdir().unwrap();
        let want = vec![255; 160 * 144 * 3];
        let mut got = want.clone();
        got[480] = 254;
        let err = compare_pixels(d.path(), &want, &got).unwrap_err();
        assert!(err.to_string().contains("1 pixels differ, first at (0, 1)"));
        let (diff, _) = pixels(&d.path().join("diff.png")).unwrap();
        assert_eq!(&diff[477..483], &[85, 85, 85, 255, 0, 64])
    }
}
