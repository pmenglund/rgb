// Play the same joypad recordings with Pocket's native CGB core. Only the
// cartridge writes to WRAM. Read the state at completed video frames.
use rgb_emulator::{Machine, StopReason, AUDIO_HZ, CGB_ENTRY, FRAME_CYCLES};
use std::{collections::BTreeMap, env, fs, path::Path};

fn advance(m: &mut Machine, mask: u8, pcm: &mut Vec<i16>) {
    let mut buf = [0i16; 8192];
    for _ in 0..8 {
        let result = m.advance(mask, FRAME_CYCLES, || false);
        let n = m.drain_audio(&mut buf);
        pcm.extend_from_slice(&buf[..n]);
        match result {
            Ok(_) => return,
            Err(e) if e.reason == StopReason::NoCompletedFrame => (),
            Err(e) => panic!("{e:?}"),
        }
    }
    panic!("LCD did not produce a frame at {:?}", m.registers())
}

fn compare(m: &Machine, dir: &Path, label: &str) {
    let expected = fs::read(dir.join(format!("{label}.rgb"))).unwrap();
    let actual = m.pixels().unwrap();
    // PyBoy expands RGB555 with zero fill, Pocket replicates the high bits.
    let diff = actual
        .iter()
        .zip(&expected)
        .filter(|(a, b)| **a >> 3 != **b >> 3)
        .count();
    assert_eq!(actual.len(), expected.len());
    if diff != 0 {
        fs::write(dir.join("mismatch.rgb"), actual).unwrap();
    }
    assert_eq!(diff, 0, "{} at {label}", dir.display());
}

fn main() {
    let out = Path::new("target/lost-raven");
    let rom = fs::read(out.join("lost-raven.gbc")).unwrap();
    for name in env::args().skip(1) {
        let dir = out.join(&name);
        let route = fs::read(out.join(format!("{name}.route"))).unwrap();
        assert_eq!(route.len() % 18, 0);
        let mut m = Machine::load(rom.clone(), CGB_ENTRY).unwrap();
        let mut samples = Vec::new();
        for _ in 0..140 {
            advance(&mut m, 0, &mut samples);
            if m.peek(0xc211) == 82 {
                break;
            }
        }
        let mut seq = m.peek(0xc211);
        assert_eq!(seq, 82);
        compare(&m, &dir, "title");
        let mut reset_ticks = 0;
        let mut seen = BTreeMap::new();
        let mut peaks = BTreeMap::new();
        let mut matches = 1;
        let mut clips = Vec::new();
        let start = m.cycles();
        for (tick, row) in route.as_chunks::<18>().0.iter().enumerate() {
            let mask = row[0];
            samples.clear();
            for _ in 0..6 {
                advance(&mut m, mask, &mut samples);
                if m.peek(0xc211) != seq {
                    break;
                }
            }
            let got: [u8; 17] = std::array::from_fn(|i| m.peek(0xc200 + i as u16));
            assert_eq!(
                got,
                &row[1..],
                "{name} tick {tick} mask {mask} PC {:04x}",
                m.registers().pc
            );
            assert_eq!(m.peek(0xc211), seq.wrapping_add(1));
            assert_eq!(m.peek(0xc2ff), 0);
            seq = seq.wrapping_add(1);
            let [mode, r, n, _, _, _, _, runes, ..] = got;
            let parts = ((runes >> (r * 2)) & 3).count_ones();
            let label = (mode, r, n, parts);
            let count = seen.entry(label).or_insert(0);
            *count += 1;
            let sample_at = match mode {
                1 => 12,
                3 => 8,
                4 => 157,
                _ => 40,
            };
            if *count == sample_at {
                compare(&m, &dir, &format!("{mode}-{r}-{n}-{parts}"));
                matches += 1;
            }
            if mode == 2 && got[9] != 0 && reset_ticks < 200 {
                assert_ne!(m.peek(0xff12) & 0xf8, 0);
                assert_ne!(m.peek(0xff1a) & 0x80, 0);
                assert_eq!(
                    (m.peek(0xff17), m.peek(0xff21)),
                    (0, 0),
                    "stale harmony or drums after continue"
                );
                reset_ticks += 1;
            }
            if mode == 2 || mode == 4 {
                let (num, peak) = peaks.entry((mode, r, parts)).or_insert((0, 0u16));
                *num += 1;
                *peak = (*peak).max(samples.iter().map(|s| s.unsigned_abs()).max().unwrap());
                if *num <= 220 {
                    clips.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
                }
            }
            if mode == 3 && *count > 3 {
                assert!(samples.iter().all(|s| *s == 0), "non-silent pause");
            }
        }
        assert_eq!(reset_ticks, if name == "retry" { 200 } else { 0 });
        assert!(peaks.values().all(|(_, peak)| *peak > 0));
        fs::write(dir.join("pocket.pcm"), clips).unwrap();
        let summary=format!("{name} {} ticks, {matches} matched RGB555 frames, {} cycles, {AUDIO_HZ} Hz, counts and peaks {peaks:?}\n",route.len()/18,m.cycles()-start);
        print!("{summary}");
        fs::write(dir.join("pocket.txt"), summary).unwrap();
    }
}
