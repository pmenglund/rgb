# Studio audio · execution

The owner accepted the [standalone plan](../../initiatives/rgb-studio/audio/PLAN.md) and authorized all six phases on 2026-12-29. Accepted SHA-256 `9d051d601e0ec85e45f1cb81d59d836d4592db7cfd2edfd6bc4f22d4d0fcfe94`. The accepted document stays byte-for-byte unchanged.

**07:11:47 UTC** · Baseline `c663c78`, isolated branch `task/AUD01-studio-audio`. Only the prior plan and its journal were untracked. Test whether one fixed-memory player can keep time while drawing a room, compose and preview from blank editors, resolve room and object events, preserve existing games, and reproduce the result from packaged tools. Track rollout and device evidence separately.

**AUD01** · The unmodified Objects production build fits 9,574 fixed ROM bytes, 1,152 art bytes, 887 world bytes and 15 static WRAM bytes. The 120-frame idle sample reached SP 56607. Prototype a native player with a 64 Hz timer, using the already mapped world bank and no mapper changes in the interrupt. The VM tracker depends on a cartridge interface, routine calls and VM event state. Compiling native steps to register data avoids that overhead. Check against 16 KiB per bank, 8 KiB WRAM including stack and 65,536 T-cycles per tick before shipping.

**AUD01 · target decision** · Native code shares a small Rust player with the data-only preview. The VM, its opcode clock and the tracker stay unchanged. The Objects starter keeps bank 2 mapped for its entire run. At 4,194,304 dots/s the timer increments at 4,096 Hz and reloads 192, so one interrupt is 65,536 dots or 15.625 ms. Each tick uses one bounded row and one sound step, without an allocation, bank refill or project callback. The original long LCD transfers delayed input when the timer fired. Prevalidating addresses and separating LCD-off writes from short VBlank batches fixed the smoke, clock wrap and scrolling regressions in local probes. A trial masking the last 40 scanlines increased jitter and was discarded. Stage the inspection payload before presentation and commit just the slot selector after it. Peak measurements are sample bounds only.

**AUD02–04** · Implemented audio v1 validation and compilation, bindings, library operations, both editors, PCM preview, history and save integration. Limits are 1 MiB per audio file, 256 steps, 64 instruments, 64 patterns, 64 orders, 64 rows per pattern and 65,536 ticks per song. An unassigned draft may be empty. Only referenced assets and the room table cost cartridge space. Preview chunks are at most 4,096 ticks. Tests cover deterministic compilation, overrides, malformed sources, wave restoration, pause, equal and lower priorities, one-shot return, looping and cursor PCM. Native Studio tests exercise draft creation, edits, Make Unique, undo, reopening and conflict detection.

**AUD05–06** · The two-cell route checks both lamp grants, denied and successful branches, three simultaneous effects, held A, save, B and Start. Inspection carries the latest audio observation and the build identity. The CLI reports effective cues and captures bounded audio statistics. Audio adoption verifies the baseline starter with pinned file hashes and stages a separately verified copy. Legacy captures initially lost their pick targets when audio fields were required. Pocket now reads these fields optionally. Local Pocket verification passed with freshly rebuilt, hash-checked fixtures and a private Python environment. Sandbox restrictions required rerunning local socket and Xcode tests outside the sandbox. Next verify the complete release tree, packaging, independent review and any repairs.

## Local verification and review

The [sound editor](sound.png), [piano roll](song.png), [instance inspector](instance.png) and [room inspector](room.png) are captures of a disposable project in a 1160 × 760 point native window. The [starter instructions](../../../examples/pressure-plate-rom/templates/objects/README.md) describe how to compose and assign both kinds of asset. Open a new Objects project or use Enable Audio in a Copy on the recognized pre-audio v3 template. Keep the release apps beside Tools. No installed tools, existing games or reviewed plans were replaced.

| Check | Result |
| --- | --- |
| AUD01 · Clock | Production four-channel fixture, 420 timer interrupts in a 425-frame window including boot, initial 64 ticks compared register by register. Maximum interval 65,552 dots, maximum ISR 15,716 dots, minimum sampled SP 56,505. Negative controls substitute silence and remove one tick. VM timing and existing compatibility expectations are unchanged. |
| AUD02 · Assets | Deterministic compilation, relocation-independent sharing of repeated songs, IDs, field inheritance, replace and delete, copy and relink, room reorder, editor-only settings, size and syntax checks. Native tests cover reopen and a concurrent change. Recovery tests exercise each exchange, repeated recovery and an external edit. |
| AUD03 · Effects | A 905-frame comparison against PyBoy covers Dock and Intake, held input, concurrent arrival, departure and object requests, save, B, the actual sentry collision and Start. All four channels active in aggregate. Rules report individual requests and acceptance. Separate wave and noise cases reported masks 4 and 8. |
| AUD04 · Music | Direct editor commands starting from empty drafts, order, loop, unique pattern, resize, cuts, undo, save and reopen. AVAudioPlayer playback, pause, resume and stop in both editors. Cursor PCM matches forward playback. A release seek to tick 65,535 took about 0.38 s on this Mac. |
| AUD05 · Integration | 1,024 rule checks in the fresh project. All five Studio scenarios passed, including the separate Guards check. A 29-step scroll through dialogue, saves and redraws produced nonzero PCM on 1,187 of 1,187 sampled frames. The same route on the pre-audio template had 137 intervals without a completed display frame versus 141 with audio. Both had six stretched frames. The timer probe uses its own scripted inputs. |
| AUD06 · Distribution | Source checks guard game, SDK, compiler and Cargo graph changes. Rejected a world v3 command advertising audio v0 before Play. A production legacy save loaded in inspected and production games, preserving battery bytes. Verified the offline host archive in an isolated prefix, built a local Release Studio, Pocket and CLI pair, and launched the disposable project with the matched pair. No external publication or flashing. |

**Budget.** The fresh production build used 12,762 fixed bytes as counted by the packer, 1,152 in bank 1, 1,379 in bank 2 and 37 static WRAM bytes. The 300-frame idle sample reached SP 56,563 with no stretched frames. The scrolling inspection build reported 14,809 fixed ROM bytes in stats, 4,052 bytes in bank 2, 92 static WRAM bytes and sampled SP 56,498. These measurements cover the fixtures only. Greater scene complexity still needs its own budget check.

**Independent review.** The architecture reviewer prompted faster cursor reconstruction, preserving custom SDK pulses, observing state per restored rule case and including all channels and suppression. QA prompted deduplication before song loop relocation, broader editor and binding tests, a real mismatched-tool probe, CI coverage and old-save replay. The UX reviewer prompted named pitch and octave controls, explicit tie order and provenance, faithful one-shot previews, locked-state navigation, accessible note actions and a pinned-header repair. Each reviewer rechecked the affected changes and reported no remaining blockers. One early debug launch closed during concurrent testing. The isolated release launch subsequently passed. The first piano roll change needed an explicit Swift return, and the negative timer test needed a mutable player binding. Both were fixed and retested.

**Limits.** The first release targets Objects with a single global track and one simultaneous effect. UGE, VGM, FX Hammer and WAV interchange remain future work. The latest-event trace is bounded. Host rules advance one synthetic tick per input. The target clock runs independently. No foreign music, external binaries or upstream playback code were imported. The fixtures use original repeated register test signals. Existing notices remain intact. The local toolchain reports a missing native integrity receipt for its existing SM83 libraries. Remote macOS/Linux CI and integration approval are outstanding. System audio was exercised programmatically. Subjective listening, device interruption, full keyboard and VoiceOver traversal, and authorized physical cartridge playback remain manual checks. Local deployment is unsigned. The exported ROM stays private pending the repository's header and rights review.

## Reproduction

Run on a Mac with the cached host and target kits, PyBoy and the pinned Pocket verification fixtures. Use a fresh output folder. To include legacy adoption, set TEST_RUNNER_STUDIO_LEGACY_OBJECTS to a built c663c784 Objects project. The clean-install job reconstructs those inputs from the pinned checkout and requires zero skips for the selected Mac tests.

```sh
cargo test --locked --offline -p rgb-game -p rgb-vm -p rgb-emulator
for package in rom studio native; do
    cargo fmt --manifest-path tools/$package/Cargo.toml --check
    cargo clippy --locked --offline --manifest-path tools/$package/Cargo.toml --all-targets -- -D warnings
    cargo test --locked --offline --manifest-path tools/$package/Cargo.toml
done
sh tools/studio/build-mac.sh "$PWD/target/AudioPair"
export RGB_STUDIO_TARGET_CLI="$PWD/target/AudioPair/Tools/bin/rgb"
RGB_STUDIO_TARGET_CLI="$RGB_STUDIO_TARGET_CLI" cargo xtask verify-studio
cargo xtask verify-pocket
cargo xtask verify-starter
```

For the release smoke use the paired command to create an Objects project outside the checkout. Run tools/studio/audio_fixture.py on that disposable project before running rgb build, rgb test --rules --json, rgb test --compare, rgb stats --frames 300 --json, rgb export and rgb play there. See [run.json](run.json) for hashes and sample results.

**08:06:53 UTC** · Local implementation and verification through AUD06 completed in 3306 seconds of wall time. The release build passed the strengthened restore check with a deliberately assigned arrival effect. Active time and token usage are unavailable. Next gates are remote CI, manual listening and integration review.
