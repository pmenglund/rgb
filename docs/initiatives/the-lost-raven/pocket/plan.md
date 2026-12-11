# Pocket audio

Own the emulator APU, Pocket session and FFI transport, macOS output and focused tests. Implement deterministic register-driven stereo sound for the game. Bound queued samples and handle pause, reset and device changes. Test silence, pitch, wave, noise, routing, timing, underflow and overflow. Preserve existing replay behavior and avoid requiring an audio device for headless use. Record test commands, limits and upstream provenance for LR01.

## Progress and decisions

- 2026-12-11 01:49:23 UTC. Started from clean owned paths at 6c8f29d23adaa72e8f44d8836146eff289c56ed1. Hypothesis before coding is that the LCD dot clock can drive all oscillators and resampling in both CPU speed modes. Use falling DIV edges for the frame sequencer. Pacing and physical output must remain outside the core. Acceptance requires tone and silence tests, transport bounds and lifecycle checks, existing replay checks and a native build.
- The cartridge owner requested a 512 KiB banked image. Add this one capacity to the validated MBC5 path and bound all Pocket ROM loaders to that maximum. Preserve the 32 KiB ROM and 128 KiB MBC5 paths. Mask the bank number to the available address lines.
- Use hardware facts from the repository’s [Pan Docs pin](https://github.com/gbdev/pandocs/tree/38c5a295bb8dbadfa3f2aa07cc56e53ae811a67a/src) (CC0-1.0). The matching local checkout contains src/Audio_Registers.md lines 16–443, src/Audio_details.md lines 43–188 and 205–217, and src/Power_Up_Sequence.md lines 281–302. Original Rust oscillator, mixer, queue and transport implementation. No external emulator implementation or music assets imported.

## Outcomes and retrospective

The native core now clocks two pulses, a wave channel and noise from emulated time. It tracks master power, DAC enable, duty, length, volume envelopes, sweep, wave RAM, output gain and routing. The fixed-rate mixer and bounded queue run independently of the host. Machine and Session drains return interleaved left/right signed 16-bit samples. The C API adds rp_audio_hz and rp_drain_audio. Swift drains on the owner queue, schedules converted buffers on the Mac mixer and discards stale playback on stop, pause or replacement. Accelerated replays stay silent. The system mixer is created only for nonzero sound. The Game menu can mute output without changing cartridge execution.

This covers the game’s register usage. The mixer approximates the analog filter. It does not reproduce every silicon revision’s retrigger, wave corruption, DAC or envelope quirks. Tests exercised the actual Mac mixer in offline mode. They did not verify a physical speaker, hot-swapping a device or a Chromatic. The existing replay schema and engine-revision check remain in place. Regenerate captures when the engine or ROM changes.

## Validation

Run these commands with the pinned Pocket host toolchain and prepared fixtures. The production session check uses the schema environment and needs permission to query its own resident memory on macOS. The native tests need Xcode’s test manager. [The Mac instructions](../../../../apps/RGBPocket/README.md) cover the audio capture.

- `cargo test -p rgb-emulator --locked --offline` passed 52 tests. The existing external CPU vector check is opt-in. Tests include both speed modes, split register writes, audio reset, pitch, channel isolation, envelopes, sweep, wave access, noise feedback, queue bounds and mapper validation.
- `cargo test --manifest-path pocket/Cargo.toml --locked --offline -p rgb-pocket-session` passed. `sh tools/pocket/verify-session.sh` then validated six production replays and 32 observations. At frame 1,300 the memory check measured 9,232 KiB resident with 598 retained pictures.
- `sh tools/pocket/verify-ffi.sh` passed lifetime, status, pointer and audio buffer checks, then replayed the saved recording. Root emulator and Pocket workspace Clippy passed for all targets with warnings denied. Both Rust formatting checks and `git diff --check` passed.
- The RGBPocket Xcode scheme passed seven native tests. This includes a 512 KiB test cartridge that routes a 512 Hz pulse left while the right output stays silent. The Xcode performance checker warned about the existing connection shutdown waiting for a lower-priority worker during the fault test.
- Each emulator produced the same six dominant pitches in the opening of the [development build](run.json). The analysis used 8,000-sample Hann windows at 0, 0.5, 1, 2, 2.5 and 3 seconds from each capture’s first nonzero sample, with a 48,000-point FFT and the strongest bin from 200 through 1,999 Hz. The two mixes differ in gain and DC offset. The result applies only to the recorded ROM hash. Retest the release cartridge separately.
- The sandbox initially blocked the Xcode test manager, audio component registry and the existing resident-memory query. All three checks passed with host access. Checking for an available mixer before starting playback also handles an inaccessible component registry. The pinned Pan Docs checkout was already present locally after a remote lookup failed.

## Architecture review follow-up

On 2026-12-11 at 02:26:27 UTC, the reviewer reported that a paced replay could lose the final note. The replay worker’s controller disconnected at completion, which also cleared the emulated sound queue. Pocket now keeps that controller alive for the final read, drains the completed replay once and starts playback even below the usual two-frame minimum. A playback completion callback retires the mixer after the last sample. If the previous read already drained the sound, one silent stereo frame marks the end of the scheduled buffers. Close, mute and replacement still cancel playback immediately.

The isolated ReplayTests build passed all eight native tests. A one-frame pulse cartridge produced the same samples when drained after the paced replay finished as when stepped live. The accelerated replay stayed silent. The offline Mac mixer produced the expected last sample both with a final audio buffer and with an earlier drain. The C bridge regression, headless replay through frame 3, FFI Clippy with warnings denied, Rust formatting and whitespace checks passed. Logs are under target/lost-raven/replay-tail-xcode.log and target/lost-raven/replay-tail-ffi.log. The running preview remained untouched.
