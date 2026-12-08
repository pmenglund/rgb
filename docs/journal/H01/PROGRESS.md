# H01 · Hardware boundaries for Rust games

## 2026-12-08 UTC · Started the portable interface

The goal is to run the same game logic against a cartridge or a host test. This step gives Rust code a way to read banked game data, sample input once per logical frame, and issue video writes. A host implementation will replay deterministic inputs and preserve the order of writes. F01 supplies the memory and frame contracts. T01’s Cloud gate and physical Chromatic work are still pending. This step can verify the interface on the host and compile it for SM83 locally.

## 2026-12-08 UTC · Ran the contract tests and compiled for SM83

The host adapter distinguishes fixed and switchable ROM windows, holds controller input stable within a frame and records repeated video writes in order. The interface compiled with the pinned target compiler. The full Mac verification passed, including the C reference build. [Interface contract](CONTRACT.md) · [Run record](hal-run.json)

## 2026-12-08 UTC · Made VBlank and bank selection observable

Architecture review found that separate write and frame calls left the timing ambiguous. The caller now submits video updates at the end of a frame and learns exactly how many fit in VBlank. A test carries the unfinished write into the next frame. Banked reads also record the requested bank and the byte returned.

## 2026-12-08 UTC · Reproduced the committed interface

A clean clone of `8378ee8` passed the host contracts and compiled the portable HAL for SM83. The revised contracts also passed Linux Cargo 1.75 tests, format and lint. Hosted CI and the physical hardware adapter remain pending. [Results](hal-run.json) · [Token usage](token-usage.json)
