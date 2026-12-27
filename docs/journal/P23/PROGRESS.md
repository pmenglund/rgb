# P23 · From Studio to a playable package

2026-12-26 06:28:36 UTC · Started from P22 at bba595c. Test whether the existing Rust editor, pinned Rust-GB mapper, save slots and replay clock can support more templates, larger games, save migrations, scenario budgets and local exports. Use Ember Vault for authoring and compatibility and Beacon Shift for multi-bank scenes. Require unchanged gameplay and screenshot expectations. Keep the cartridge and publication paths offline.

06:34 UTC · Rust-GB packed the artwork and the level data in separate switched banks. PyBoy finished the 214-step route, but the Rust core rejected the new 64 KiB DMG profile before boot. Extended the loader to recognize this battery cartridge. A mapper test now changes ROM banks with RAM enabled and rejects a damaged upper bank.

06:37 UTC · The unchanged dungeon, platformer and relay scenarios passed in both emulators. Added the pixel editor to the four map-based starters. Room edits and PNG edits have separate revisions. Ember Vault pins save order independently of the room list. The relay compiler gives each deck a permanent byte ID.

06:39 UTC · The idle lighthouse used one sprite, while the route reached three. The 2,982-tick test spent 226 ticks without a completed picture. Added limits and JSON results to gameplay tests. The first local game package contained a production cartridge, a 160×144 preview and instructions. The ZIP stays out of source and public artifacts.

06:42 UTC · The Mac clean-install exercise built all five starters. Changing dungeon and platformer pixels changed their cartridges. Reordering dungeon rooms left its ROM digest unchanged. The game ZIP passed checksum verification. A replay with a zero-sprite limit failed as expected.

06:43 UTC · Filled a level bank with 24 rooms and 128 dialogue pages, 14,835 bytes total. Both emulators found the last page after taking a door to the reordered room. Loaded a v1 checkpoint on a wall in the inspected game, resumed at the room spawn and checked both RAM slots after Select.

06:46 UTC · Foundation reproduced the pinned reference ROM. The Rust suites, headless Chrome and separate PyBoy power-cycle tests passed. Started independent QA and security review and repeated the clean installation on two hosts. [Run record](run.json) · [Blog notes](BLOG.md)

06:47 UTC · Two exports of the same game matched byte for byte. Extracted a ZIP, verified all nine checksums and confirmed a third export refused to overwrite it. Independent security review found no actionable issues in the file handling, dependencies or editor boundary.

06:49 UTC · QA reproduced a Color-only startup rejection. The previous loader assumed a 512 KiB battery cartridge for Color. The smaller profiles now work with a Color startup too. Loading the game exposed a blank palette. The target initializes grayscale palette zero before drawing. PyBoy supplies the high five bits of each channel, so we applied the existing Pocket RGB555 expansion for independent Color captures. An intro checkpoint matched on both emulators. Monochrome and Color screenshots use different shades and need separate references.

06:51 UTC · Verified the entire 214-step route using the previous Studio document in the new relay starter. Legacy worlds retain their ordinal IDs. A fresh Ember Vault built and exported both DMG and Color games. The Color intro and hybrid walkthrough matched PyBoy.

06:54 UTC · The macOS and Linux source installations produced identical production SHA-256 values for all five starters and the same 2,982-tick report. The Mac run repeated with the Color correction and checked all four preview shades. QA cleared the fix on re-review. Twenty-nine additional Pocket session tests passed. The final source archive reproduced byte for byte from `7fc1c64`. Local verification and review took 1,534 seconds including overlapping work. Hosted CI awaits a PR. No hardware access, release or publication took place.

07:01:37 UTC · Started integration from `2fb915c` on the same Mac. Require green Foundation, Native RGB and RGB Pocket checks for [PR #17](https://github.com/pmenglund/rgb/pull/17) before merging. The [first Pocket run](https://github.com/pmenglund/rgb/actions/runs/51912831164/job/160501833922) stopped while generating named inspection data. The optional bank dependency changed the starter lock even in single-bank builds.

07:09 UTC · Matched the dependency list to the starter manifest and verified the old layout from `5903b1a` with locked offline Cargo metadata. In the pinned SM83 shell, `python3.13 -B tools/test-rom-tools.py` passed all nine comparisons. `sh tools/build-pressure-plate.sh target/ci17/plate` and `python3.13 -B tools/pocket/build-inspection.py target/ci17/plate` passed the ordinary, named, faulty and relocated builds. Production SHA-256 remains `50692b0c5b47b470c18da51aed9fcaa0435b1d01eea5dd139cedcf6b91b2136d`. The first separate authoring replay hit a sandbox restriction binding the local editor port.

2026-12-27 01:26:58 UTC · Resumed PR #17 at `9cd17f8`. The authoring suite passed all five starters with local editor access. [Pocket's second run](https://github.com/pmenglund/rgb/actions/runs/51913574522/job/160504218355) reached Cargo metadata and failed offline because the reviewed inputs predate the banked starter. The owner requested the merge in response to the proposal for two pinned downloads. Keep the trusted checkout unchanged, verify the missing crates before PR checkout and require all five jobs to pass on the new head.

01:28 UTC · Reproduced the offline failure in a separate Cargo home. Adding only `document-features@0.2.12` and `litrs@1.0.0` with checksums from the starter lock let `cargo fetch --locked --offline --manifest-path examples/pressure-plate-rom/Cargo.toml` pass. The workflow test rejected three deliberate edits to a version, checksum and archive name. Actionlint, both Pocket workflow tests and all 21 owner merge tests passed. Follow [the PR checks](https://github.com/pmenglund/rgb/pull/17/checks) for hosted results.

01:29:03 UTC · Independent security review verified the pinned archives and isolation with no findings. [Local repair record](ci-repair.json) · Hosted verification and merge pending.

01:36 UTC · [Pocket verified both downloads](https://github.com/pmenglund/rgb/actions/runs/52038213873/job/160900594432) and built the relocated starter. The next locked build caught a stale multicart lock. Its disposable workspace includes Pressure Plate, so Cargo needs the same six bank dependencies even when the feature is disabled. The earlier parity builds were able to rewrite their local lockfiles.

01:37 UTC · Regenerated the multicart lock offline in a disposable workspace. All six added packages match the starter lock. Added an explicit lock comparison to both parity builds. In the SM83 shell, `python3.13 -B tools/test-rom-tools.py` passed all 11 comparisons. Both plain and inspected save-enabled builds passed `sh tools/build-multicart.sh lost-raven pressure-plate lantern-room` with locked metadata. Pocket and PyBoy passed the three-game smoke route and the save-switch tests, including three reopens and six Raven variants per emulator.
