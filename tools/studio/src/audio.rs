//! Bounded, data-only preview. No game executable, file names or native callbacks.
// SPDX-License-Identifier: MIT
#[path = "../../../crates/rgb-game/src/audio.rs"]
pub mod playback;
use super::Result;
use playback::{Cue, Output, Player};
use rgb_emulator::AudioPreview;
use rgb_rom::audio::Compiled;
use serde_json::Value;
use std::io::{self, Read, Write};

struct Synth(AudioPreview);
impl Output for Synth {
    fn write(&mut self, a: u16, v: u8) {
        self.0.write(a, v)
    }
}
fn section(input: &mut impl Read, max: usize) -> Result<Vec<u8>> {
    let mut len = [0; 4];
    input.read_exact(&mut len)?;
    let n = u32::from_le_bytes(len) as usize;
    if n > max {
        return Err("Audio section too large".into());
    }
    let mut data = vec![0; n];
    input.read_exact(&mut data)?;
    Ok(data)
}
pub fn run() -> Result<()> {
    let mut input = io::stdin().lock();
    let world = section(&mut input, 131072)?;
    let source = section(&mut input, 1048576)?;
    let options: Value = serde_json::from_slice(&section(&mut input, 4096)?)?;
    if options["version"] != 1 {
        return Err("Expected audio protocol v1".into());
    }
    let w = rgb_rom::studio::compile(&world)?;
    let world = serde_json::from_slice(&world)?;
    let available = 16384 - w.cells.len() - w.objects.len();
    let ids = ["sound", "song"].map(|key| options[key].as_str().unwrap_or(""));
    if ids == ["", ""] && options.get("event").is_none() {
        let audio = rgb_rom::audio::compile(&world, &source, available, &[])?;
        return Ok(serde_json::to_writer(io::stdout(), &audio.report)?);
    }
    // Never treat untrusted effect bytes as song records or vice versa.
    let doc: Value = serde_json::from_slice(&source)?;
    for (id, k) in ids.iter().zip(["sounds", "songs"]) {
        if !id.is_empty()
            && !doc[k]
                .as_array()
                .is_some_and(|items| items.iter().any(|v| v["id"] == *id))
        {
            return Err("Unknown preview selection".into());
        }
    }
    if let Some(event) = options.get("event") {
        // Event listening uses the actual room table, including destination policy.
        // Map save IDs to slots here. Never take a byte offset from the client.
        let compiled = rgb_rom::audio::compile(&world, &source, available, &[])?;
        let entry = |id: &Value| -> Result<Cue> {
            let index = world["rooms"]
                .as_array()
                .ok_or("Missing rooms")?
                .iter()
                .position(|r| r["id"] == *id)
                .ok_or("Missing preview room")?;
            let mut c = playback::cue(&compiled.bytes, index as u8, 0);
            // The caller already ranked all simultaneous sound requests.
            c.effect = 0;
            Ok(c)
        };
        let action = match event["action"].as_str() {
            Some("continue") => 0,
            Some("play") => 1,
            Some("restart") => 2,
            Some("stop") => 3,
            Some("return") => 4,
            Some("once") => 5,
            _ => return Err("Invalid preview action".into()),
        };
        let context = Transition {
            room: entry(&event["room"])?,
            destination: event.get("destination").map(entry).transpose()?,
            action,
        };
        return render_event(
            &compiled,
            ids,
            &options,
            Some(context),
            &mut io::stdout().lock(),
        );
    }
    let compiled = rgb_rom::audio::compile(&world, &source, 16384, &ids)?;
    render(&compiled, ids, &options, &mut io::stdout().lock())
}

fn render(c: &Compiled, ids: [&str; 2], options: &Value, out: &mut impl Write) -> Result<()> {
    render_event(c, ids, options, None, out)
}

struct Transition {
    room: Cue,
    destination: Option<Cue>,
    action: u8,
}

fn render_event(
    c: &Compiled,
    ids: [&str; 2],
    options: &Value,
    event: Option<Transition>,
    out: &mut impl Write,
) -> Result<()> {
    let assets = &c.report["assets"];
    let [effect, track] = ids.map(|id| assets[id]["offset"].as_u64().unwrap_or(0) as u16);
    let start = options["start"].as_u64().unwrap_or(0);
    let count = options["ticks"].as_u64().unwrap_or(64);
    if start > 65536
        || !(1..=4096).contains(&count)
        || (effect == 0 && track == 0 && event.is_none())
    {
        return Err("Choose a nonempty selection of up to 64 seconds".into());
    }
    let mask = (options["channels"].as_u64().unwrap_or(15) & 15) as u8;
    let mut out_chip = Synth(AudioPreview::default());
    for (a, v) in [
        (0xff26, 0),
        (0xff26, 128),
        (0xff24, 119),
        (0xff25, mask * 17),
    ] {
        out_chip.write(a, v)
    }
    let mut player = Player::NEW;
    let mut command = Cue {
        effect,
        track,
        action: 1,
    };
    if let Some(transition) = &event {
        player.dispatch(
            &c.bytes,
            Cue::default(),
            Some(transition.room),
            0,
            &mut out_chip,
        );
        command.action = transition.action;
    }
    let mut bytes = Vec::with_capacity(3000);
    let mut pcm = [0; 1500];
    for tick in 0..start + count {
        // Half a second of room music makes Continue and Restart distinguishable.
        if tick == if event.is_some() { 32 } else { 0 } {
            player.dispatch(
                &c.bytes,
                command,
                event.as_ref().and_then(|e| e.destination),
                0,
                &mut out_chip,
            );
        }
        player.tick(&c.bytes, &mut out_chip);
        if tick < start {
            out_chip.0.seek_tick();
        } else {
            out_chip.0.render_tick(&mut pcm);
            bytes.clear();
            for s in pcm {
                bytes.extend(s.to_le_bytes())
            }
            out.write_all(&bytes)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn pulse_preview_obeys_clock_and_mute() {
        let w = serde_json::from_slice(include_bytes!(
            "../../../examples/pressure-plate-rom/templates/objects/assets/studio.json"
        ))
        .unwrap();
        let a = include_bytes!(
            "../../../examples/pressure-plate-rom/templates/objects/assets/audio.json"
        );
        let c = rgb_rom::audio::compile(&w, a, 16384, &["confirm"]).unwrap();
        let mut samples = vec![];
        render(&c, ["confirm", ""], &json!({"ticks":22}), &mut samples).unwrap();
        assert_eq!(samples.len(), 22 * 3000);
        assert!(samples.iter().any(|&b| b != 0));
        let mut mute = vec![];
        render(
            &c,
            ["confirm", ""],
            &json!({"ticks":1,"channels":0}),
            &mut mute,
        )
        .unwrap();
        assert!(mute.iter().all(|&b| b == 0));
    }
}

#[cfg(test)]
mod target {
    use super::playback::{cue, Output, Player};
    use rgb_emulator::{Machine, Step, DMG_ENTRY, FRAME_CYCLES};

    #[derive(Default)]
    struct Trace(Vec<(u16, u8)>);
    impl Output for Trace {
        fn write(&mut self, address: u16, value: u8) {
            self.0.push((address, value))
        }
    }

    fn steady_clock(interrupts: &[u64]) -> bool {
        let span = interrupts.last().unwrap() - interrupts[0];
        span.abs_diff((interrupts.len() - 1) as u64 * 65536) < 32768
            && interrupts.windows(2).all(|w| w[1] - w[0] < 98304)
    }

    #[test]
    #[ignore = "requires the generated audio ROM"]
    fn cartridge_clock() {
        let mut m = Machine::load(
            std::fs::read(std::env::var("RGB_AUDIO_ROM").unwrap()).unwrap(),
            DMG_ENTRY,
        )
        .unwrap();
        let path = std::path::PathBuf::from(std::env::var("RGB_AUDIO_ROM").unwrap());
        let data =
            std::fs::read(path.ancestors().nth(3).unwrap().join("assets/audio.bin")).unwrap();
        let mut reference = Player::NEW;
        let mut expected = Trace::default();
        reference.dispatch(
            &data,
            Default::default(),
            Some(cue(&data, 0, 0)),
            0,
            &mut expected,
        );
        m.watch_audio();
        let mut interrupts = vec![];
        let mut peak = 0;
        let mut voices = 0;
        let mut min_sp = u16::MAX;
        let mut costs = vec![];
        let mut sound = [0; 2048];
        let mut in_tick = false;
        for i in 0..425 {
            m.set_buttons(match i {
                40..=141 => 1,
                147..=151 => 16,
                205..=210 => 64,
                290..=294 => 32,
                _ => 0,
            });
            while m.cycles() < (i + 1) * FRAME_CYCLES {
                let step = m.step().unwrap();
                if step == (Step::Interrupt { vector: 0x50 }) {
                    if interrupts.is_empty() {
                        m.take_writes();
                    }
                    interrupts.push(m.cycles());
                    in_tick = true;
                }
                if in_tick {
                    min_sp = min_sp.min(m.registers().sp);
                    assert_eq!(m.bank(), 2);
                    if m.registers().ime {
                        let observed = m.take_writes();
                        assert!(!observed.overflow);
                        if interrupts.len() <= 64 {
                            expected.0.clear();
                            reference.tick(&data, &mut expected);
                            let actual = observed
                                .events
                                .iter()
                                .map(|w| (w.address, w.value))
                                .collect::<Vec<_>>();
                            assert_eq!(actual, expected.0, "audio tick {}", interrupts.len());
                            if interrupts.len() == 1 {
                                // A silent entry instead of the fixture's four-channel
                                // cue must be detectable even with a running timer.
                                let mut wrong = Trace::default();
                                let mut silent = Player::NEW;
                                silent.tick(&data, &mut wrong);
                                assert_ne!(actual, wrong.0);
                            }
                        }
                        costs.push(m.cycles() - interrupts.last().unwrap());
                        in_tick = false;
                    }
                }
            }
            let n = m.drain_audio(&mut sound);
            if i > 35 {
                peak = peak.max(
                    sound[..n]
                        .iter()
                        .map(|s| s.unsigned_abs())
                        .max()
                        .unwrap_or(0),
                );
                voices |= m.peek(0xff26) & 15;
            }
        }
        let longest = interrupts.windows(2).map(|w| w[1] - w[0]).max().unwrap();
        eprintln!(
            "ticks {} max interval {} peak {} active mask {} min SP {} max ISR {}",
            interrupts.len(),
            longest,
            peak,
            voices,
            min_sp,
            costs.iter().max().unwrap()
        );
        assert!(steady_clock(&interrupts));
        assert!(*costs.iter().max().unwrap() < 65536);
        assert!(peak > 0 && voices == 15 && interrupts.len() > 300);
        interrupts.remove(150);
        assert!(
            !steady_clock(&interrupts),
            "missed a dropped timer interrupt"
        );
    }
}

#[cfg(test)]
mod transport {
    use super::*;
    use serde_json::json;

    #[derive(Default)]
    struct Writes(Vec<(u16, u8)>);
    impl Output for Writes {
        fn write(&mut self, a: u16, v: u8) {
            self.0.push((a, v))
        }
    }
    fn fixture() -> Compiled {
        let w = serde_json::from_slice(include_bytes!(
            "../../../examples/pressure-plate-rom/templates/objects/assets/studio.json"
        ))
        .unwrap();
        let mut b: Value = serde_json::from_slice(include_bytes!(
            "../../../examples/pressure-plate-rom/templates/objects/assets/audio.json"
        ))
        .unwrap();
        let mut v = b["sounds"][0]["steps"][0]["voice"].clone();
        v["channel"] = json!(2);
        let mut second = v.clone();
        second["id"] = json!("second");
        second["wave"] = json!(vec![15; 32]);
        b["sounds"][0]["steps"] =
            json!([{"voice":v,"ticks":3,"pitch":1100},{"voice":v,"ticks":2,"pitch":-2}]);
        b["sounds"][1]["priority"] = json!(0);
        b["songs"] = json!([{"id":"a","name":"Test","tempo":2,"instruments":[v,second],
            "patterns":[{"id":"p","name":"Test","cells":[
                {"row":0,"channel":2,"pitch":1200,"instrument":"tone"},
                {"row":1,"channel":2,"pitch":1400,"instrument":"second"},
                {"row":3,"channel":2,"pitch":-1,"instrument":"tone"}]}],
            "order":["p","p"],"loopStart":1}]);
        let mut other = b["songs"][0].clone();
        other["id"] = json!("b");
        other["tempo"] = json!(1);
        b["songs"].as_array_mut().unwrap().push(other);
        rgb_rom::audio::compile(
            &w,
            &serde_json::to_vec(&b).unwrap(),
            16384,
            &["a", "b", "confirm", "denied", "hit"],
        )
        .unwrap()
    }
    #[test]
    fn preemption_and_current_wave_restore() {
        let c = fixture();
        let id = |s: &str| c.report["assets"][s]["offset"].as_u64().unwrap() as u16;
        let d = &c.bytes;
        let mut out = Writes::default();
        let mut p = Player::NEW;
        let effect = |name: &str| Cue {
            effect: id(name),
            ..Default::default()
        };
        let room = Cue {
            action: 1,
            track: id("a"),
            ..effect("confirm")
        };
        assert_eq!(
            p.dispatch(d, effect("confirm"), Some(room), id("denied"), &mut out),
            id("confirm")
        );
        p.tick(d, &mut out);
        assert!(out.0.contains(&(0xff1d, 1100u16 as u8)));
        assert_eq!(p.dispatch(d, effect("denied"), None, 0, &mut out), 0);
        out.0.clear();
        for _ in 0..2 {
            p.tick(d, &mut out)
        }
        assert!(out.0.is_empty());
        p.tick(d, &mut out);
        assert!(out.0.contains(&(0xff30, 255)));
        assert!(out.0.contains(&(0xff1d, 1400u16 as u8)));
        assert_eq!(
            p.dispatch(d, effect("confirm"), None, 0, &mut out),
            id("confirm")
        );
        p.pause(d, true, &mut out);
        p.tick(d, &mut out);
        assert_eq!(p.ticks, 4);
        p.pause(d, false, &mut out);
        for _ in 0..6 {
            p.tick(d, &mut out)
        }
        assert_eq!(p.effect, 0);
        assert_eq!(p.track, id("a"));
    }
    #[test]
    fn door_base_one_shot_and_cursor_are_exact() {
        let c = fixture();
        let d = &c.bytes;
        let mut p = Player::NEW;
        let mut out = Writes::default();
        let play = |id: &str, action| Cue {
            track: c.report["assets"][id]["offset"].as_u64().unwrap() as u16,
            action,
            effect: 0,
        };
        let a = play("a", 1);
        let b = play("b", 5);
        p.dispatch(d, b, Some(a), 0, &mut out);
        for _ in 0..128 {
            p.tick(d, &mut out)
        }
        assert!(p.once);
        assert_eq!(p.track, b.track);
        p.tick(d, &mut out);
        assert!(!p.once);
        assert_eq!(p.track, a.track);
        p.dispatch(d, Default::default(), Some(a), 0, &mut out);
        out.0.clear();
        p.tick(d, &mut out);
        assert!(out.0.is_empty());
        p.dispatch(d, play("a", 2), None, 0, &mut out);
        p.tick(d, &mut out);
        assert!(out.0.contains(&(0xff1d, 1200u16 as u8)));
        p.dispatch(d, b, None, 0, &mut out);
        p.dispatch(d, Default::default(), Some(Default::default()), 0, &mut out);
        assert_eq!(p.track, a.track);
        p.dispatch(d, play("b", 3), None, 0, &mut out);
        assert_eq!(p.track, 0);
        p.dispatch(d, play("b", 4), None, 0, &mut out);
        assert_eq!(p.track, a.track);
        let mut full = vec![];
        render(&c, ["", "a"], &json!({"ticks":260}), &mut full).unwrap();
        let mut seek = vec![];
        render(&c, ["", "a"], &json!({"start":255,"ticks":5}), &mut seek).unwrap();
        assert_eq!(&full[255 * 3000..], seek);
        assert!(seek[3000..].iter().any(|&b| b != 0));
        let preview = |action, id| {
            let mut bytes = Vec::new();
            render_event(
                &c,
                ["", id],
                &json!({"ticks":168}),
                Some(Transition {
                    room: a,
                    destination: None,
                    action,
                }),
                &mut bytes,
            )
            .unwrap();
            bytes
        };
        let keep = preview(0, "");
        assert_eq!(keep, preview(1, "a"));
        assert_ne!(keep, preview(2, "a"));
        let once = preview(5, "b");
        assert_eq!(&once[..32 * 3000], &keep[..32 * 3000]);
        assert!(once[160 * 3000..].iter().any(|&b| b != 0));
        assert!(preview(3, "")[160 * 3000..].iter().all(|&b| b == 0));
    }
    #[test]
    #[ignore = "release seek benchmark, invoked by Studio scenarios"]
    fn last_window() {
        let start = std::time::Instant::now();
        let mut pcm = Vec::new();
        render(
            &fixture(),
            ["", "a"],
            &json!({"start":65535,"ticks":2}),
            &mut pcm,
        )
        .unwrap();
        assert_eq!(pcm.len(), 6000);
        assert!(pcm[3000..].iter().any(|&b| b != 0));
        eprintln!("Final cursor seek {:?}", start.elapsed());
        assert!(start.elapsed().as_secs() < 30);
    }
}
