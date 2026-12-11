# RP11 · RGB Pocket performance

Measure host costs on The Lost Raven without changing game timing, audio, history length, capture APIs or the ROM. Start from 16e97fe. Aim to halve CPU time and peak resident memory on the default ten-second moving workload. This is a working target for the experiment.

## Plan layout

The [core](core/plan.md) and [Mac](mac/plan.md) tasks own the emulation and display paths. This file owns the session and measurements. The [run log](../../../journal/RP11/PROGRESS.md) records hypotheses, commands, measurements, tradeoffs and open issues. Local artifacts go in target/rp11.

## Progress

- [x] Inspected the current checkout and sampled the running Mac build.
- [x] Benchmark release builds, retaining the same history and sound.
- [x] Reduce snapshot, emulator and screen presentation costs.
- [x] Compare replays, timing, historical captures, sound and resource use, then review.

## Decisions and validation

Replay identical recorded buttons in fresh processes. Compare median process CPU and peak RSS on the title, a static pause and scrolling gameplay. Verify frame, memory and PCM agreement before accepting speedups. Preserve capture pin lifetime and eviction. Prefer a bulk read of the active banks over a second mutable memory map. Retain the newest picture for display and use a lossless bounded representation for older pictures.

## Surprises and outcome

The live process sample put LCD work and memory reads above the sound mixer. Isolating the screen alone cut scrolling CPU time by 57.5% and reduced peak memory by 1.6%. Most of the memory benefit came from storing historical images as runs. On the reviewed build, the Mac test used 58.4% less CPU and 39.2% less peak RSS. The headless ten-second history test used 48.0% less CPU and 75.9% less peak RSS. This met one of the two experimental targets in each test. The [measurements and reproduction steps](../../../journal/RP11/PROGRESS.md) cover the tradeoffs and verification.
