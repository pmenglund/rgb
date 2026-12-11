# Original score

Own examples/lost-raven-rom/src/music.rs. Compose original four-channel music with three themes, immediate pickup chimes and bar-aligned additions. Preserve the three-note call and reserve its reply for the reunion. Score the beacon, damage, cast and game over. Test the register stream and arrangement changes. Record the results for LR01.

## LR01 score work

Started 2026-12-11 01:49:42 UTC at 6c8f29d23adaa72e8f44d8836146eff289c56ed1. The cartridge provides a safe register writer and one tick per video frame. A fixed table of eight-step phrases should leave enough room for gameplay while keeping arrangement changes on the downbeat. Check the actual register sequence, tempo, rests, effects, pause and reset on host. The integration run will measure the complete SM83 program and capture playback.

The music and player are original. Register facts come from [Pan Docs, Audio Registers](https://github.com/gbdev/pandocs/blob/38c5a295bb8dbadfa3f2aa07cc56e53ae811a67a/src/Audio_Registers.md), CC0-1.0, lines 16–74, 108–233, 234–374 and 375–445.

## Outcome

Huginn calls D5, A5, G5 in the title and each realm. Muninn answers E5, F5, D5 only at the reunion. Midgard’s plucked theme moves every 12 frames, Jötunheim’s hollow pulse every 16, and Asgard’s gallop every 10. Pickup chimes briefly borrow the harmony channel. Damage takes priority over a cast or drum on the noise channel. Each ending lasts 192 ticks.

Reproduce the host checks from the repository root.

```sh
mkdir -p target/lost-raven
rustfmt --check --edition 2021 examples/lost-raven-rom/{src,tests}/music.rs
rustc --edition=2021 -D warnings --test examples/lost-raven-rom/tests/music.rs -o target/lost-raven/music-tests
target/lost-raven/music-tests
clippy-driver --edition=2021 --test -D warnings examples/lost-raven-rom/tests/music.rs -o target/lost-raven/music-clippy
```

An isolated T01 cartridge built with `cargo gb build` played 1,560 frames per theme. It picked up runes on frames 400 and 800, cast on 1,140, took damage on 1,200, paused from 1,250 to 1,260, then played a cue at 1,320. PyBoy measured nonzero PCM in each arrangement and silence inside the pause and after each cue. The first probe assumed the frame marker always changed before LY returned to zero. Starting the APU and playing the first note could cross that boundary. Sampling consecutive display frames confirmed the following update caught up. A separate host test initially picked up the rune before the first downbeat. Moving that pickup into the bar correctly tested the pending change across pause.

This measures the isolated score. The game’s integrated recordings and physical playback remain separate acceptance checks.

```json
{
  "task": "LR01",
  "run": "score",
  "end_utc": "2026-12-11T01:57:07+00:00",
  "wall_seconds": 445,
  "active_seconds": null,
  "tokens": null,
  "result_commit": null,
  "human_interventions": [],
  "host_rustc": "1.100.1",
  "sm83_rustc": "1.101.0-nightly 09f857042",
  "host_tests_passed": 5,
  "fmt": "pass",
  "clippy": "pass",
  "isolated_cartridge": {
    "sha256": "2e53d85c75e05ef1adc3dcee3f8e10992c91725dbe07b6dc88ecb76b9bd7775e",
    "packed_bytes_including_driver": 2657,
    "pyboy": "2.9.0",
    "frames": 6240,
    "pcm_hz": 48000,
    "opening_peaks_hz": [
      589.8,
      881.0,
      783.8
    ],
    "pause_stddev": 0,
    "cue_tail_stddev": 0
  }
}
```
