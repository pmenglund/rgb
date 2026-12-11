# LR01 · The Lost Raven

Started 2026-12-11 01:43:16 UTC from clean 6c8f29d23adaa72e8f44d8836146eff289c56ed1 in the isolated 3bf8 checkout, branch task/LR01-lost-raven. Host is Apple Silicon macOS with Homebrew Rust and Cargo 1.100.1. The [implementation plan](../../initiatives/the-lost-raven/plans.md) defines acceptance and dependencies. The user approved the default design and implementation.

Hypothesis before coding. A native Rust loop fits in the fixed cartridge window if data lives in switchable banks. Game Boy register writes can drive the same score on both emulators and Chromatic. Inspect capacity and actual captures before drawing conclusions. The baseline has no integrated Pocket playback. No hardware write is authorized.

## Result

The local game in [examples/lost-raven-rom](../../../examples/lost-raven-rom/README.md) has a title, quest, 48 bidirectional rooms, 12 other screens, three themes, both raven calls, two optional pickups per realm and a single continue. Streamed art uses 30 MBC5 banks with two views per bank. The program ends at byte 9,199 of the 16,384-byte fixed window. The linker reports 15 bytes of static WRAM before the shadow sprite buffer. The stack starts at E000. No stack high-water measurement was taken.

The SHA-256 of the 524,288-byte CGB-only image is `e5f1a5863121febd98a69d7e029f7c14724bfa0f52a3ec48634aa28867be7f78`. An isolated source-only rebuild produced the same bytes. The 32 KiB linker output is an intermediate. Open `target/lost-raven/lost-raven.gbc`.

## Verification

With the [T01 compiler, packager and PyBoy environment](../T01/BUILD.md), run `cargo xtask verify-lost-raven`. The build checks the pinned toolchain, flat header, lockfile, ROM and WRAM placement, tile capacity, sprite budget and view count. The route generator uses the Rust rules to find legal inputs. Each emulator receives only joypad events. Both must independently match the published state after every tick, then agree on selected frames after converting to RGB555. Six rules tests and five score tests also passed.

| Route | Game ticks | Matched pictures | Result |
| --- | ---: | ---: | --- |
| six | 15,796 | 61 | All six runes and credits |
| bare | 15,964 | 55 | No runes, beacon and full reunion |
| return | 40,308 | 121 | Backtracked from all three goals, collected both runes in reverse order |
| retry | 10,249 | 42 | Checkpoint, exhausted lives, one continue, second Game Over and a fresh title |

The direct and return runs took about 4 min 26 s and 11 min 18 s respectively, using emulated clock cycles. These are optimized input replays. A new player has yet to time the 10–15 minute target. The tests prove feasibility of particular routes. They do not measure how readily a player discovers them.

The title, pause, quest, all three victories, Game Over and credits are in the comparison set. Each arrangement and victory generated stereo samples. The 200 ticks after the continue had a live melody and wave DAC with both the harmony and drum envelopes cleared. Pocket and PyBoy both produced 588, 880, 785, 294, 350 and 330 Hz at six sampled title offsets. The Mac AVAudioEngine offline mix yielded 193,913 stereo frames at 48 kHz. Live Mac loopback captured game sound while Return, X, Right and Z moved through the title, quest and dock. A separate app identifier isolated the live test from an existing RGB Pocket window. The preview was left on the in-game pause screen.

Both workspaces passed `cargo fmt --all --check`, `cargo test --workspace --locked --offline` and `cargo clippy --workspace --locked --offline --all-targets -- -D warnings` from their own roots. The root suite had 74 passes and Pocket had 18. Host test programs also passed rustfmt and Clippy. With a previously prepared public fixture directory selected through RGB_POCKET_COMPAT, `cargo xtask verify-pocket-compat` passed all ten DMG and four CGB cases. The [Pocket record](../../initiatives/the-lost-raven/pocket/plan.md) includes the C bridge, native tests, recording playback, sound fidelity scope and Mac sandbox retries.

## Findings and review

The first title reused letter patterns and corrupted its prompt. The final masthead and prompt have disjoint tiles. Testing the return route exposed deep landings in Midgard and Asgard. Raising those ledges made the return crossings more reliable. The high and low rune routes alternate between realms. A room reload can span more than one video frame. The verifier waits for the next published sequence and fails if a tick is lost.

The QA review found missing menu and ending comparisons and an audio check that could miss stale music after a continue. The revised tests compare those cards and check each channel’s role after a continue. Architecture review found that ending a paced recording could discard its final sound. The playback controller now retains the tail until the Mac has drained it. Eight native tests passed, including last-frame audio. The final Release build succeeded.

## Evidence and remaining work

[Machine-readable record](run.json). Local artifacts under `target/lost-raven/` include layout.json, clean-build.log, review-replay.log, the four route directories, final-mixer/result.json, mac-final.wav, the-lost-raven.mp4 and ReleaseBuild/Build/Products/Release/RGBPocket.app. The 32-second highlights are actual PyBoy gameplay with the game’s own sound. No public upload, cartridge write, staging, commit or CI integration occurred.

No matching USB device or writer appeared and chromatic-cli was unavailable. This cannot rule out an unconnected handheld. For a physical result, record the owner-allowlisted cartridge identity and firmware, verify the loaded image against the hash above, test all three realms, capture color video and listen to the chimes, added voices, continue reset and final reply. The [hardware workflow](../../workstreams/HARDWARE.md) applies. Physical Chromatic playback, human completion time and physical audio-device hot swapping remain unverified.

## Sources

The art, levels, score and game logic are original. Hardware facts follow [Pan Docs](https://github.com/gbdev/pandocs/tree/38c5a295bb8dbadfa3f2aa07cc56e53ae811a67a/src) at 38c5a295bb8dbadfa3f2aa07cc56e53ae811a67a, SPDX CC0-1.0. Relevant sections are Joypad_Input.md FF00, OAM_DMA_Transfer.md FF46 and bus conflicts, VDMA.md FF51–FF55, CGB_Registers.md FF4F, Palettes.md FF68–FF6B and MBC5.md 2000–2FFF. [Score](../../initiatives/the-lost-raven/score/plan.md) and [Pocket](../../initiatives/the-lost-raven/pocket/plan.md) cite the audio sections. The standalone manifest and pinned gb-rt dependency follow examples/boot-rom at the baseline. Cartridge checksum handling follows tools/package-demo.py at the same commit. Keep the runtime and its startup header local under the project’s publication rules.

Local run closed at 2026-12-11 02:35:12 UTC after 3,116 wall seconds. This includes parallel work and waiting. Active time, token totals and queue time are unavailable.
