# PAL04 · Game Boy Color previews

Start 2026-12-29 04:19:57 UTC on 2e26a55e4b072e13f03eebe0cb4ee8dcc76e3884.

The editor uses fixed green shades for indexed art while the game applies background and sprite palettes. Read the project's actual color data with a bounded, optional preview mapping. Preserve shade indices and existing edits. Match the player, other poses, scenery, swatches, thumbnails and room colors to Play, including sprite transparency and static details. Keep monochrome behavior when no color profile is present. Test the real project from a disposable copy and both installed versions.

Dependencies include the linked room and pose editors, the game palette and detail files, Xcode and the paired command line tools. Next action is to check the color and tile mappings against the game's source and built assets.

## Outcome

The editor uses a read-only project palette map and colors.bin from the game. It preserves the original 2-bit pixel indices and draws sprite index zero as transparency. Room and World display per-row palettes and static decorations. A shared terrain tile has one representative palette in the sprite editor. No palette authoring, save-format change or gameplay changes. See [profile format](../../../apps/RGBStudio/README.md#game-boy-color-artwork).

Local MIT references are crates/rgb-emulator/src/color.rs Color::write lines 57–65 at the baseline above, and Still Playing src/video.rs Display::load and actors lines 185–211 and 263–348, src/lib.rs DATA, and tools/rom/src/still_playing.rs expand. The game is a local project without a commit. See [run.json](run.json) for the input hashes, including its palette bank, detail and compiler files. No external code, private game artwork or screen captures included.

The disposable Studio16 project verified all 2,880 room cells against compiled tile pixels, all room row palettes and all eight poses. The captured Walk left and Dog sprites matched 303 visible pixels within one sRGB channel step after accounting for the embedded Display P3 profile. All 209 remaining pixels showed the transparency grid. The first sampler treated P3 as calibrated RGB and was corrected. Painting, undo, save and reopen kept palette bytes intact. Invalid mappings and absent files have monochrome fallback coverage.

The parallel suites received SIGTERM during testStarterReceipt. The cause was not established. Without code or test changes, separate runs passed. This suite had 37 passes, zero failures, 1 unrelated isolated repair skip and 1 runtime warning(s). The isolated repair requires private builds and an offline VM. Strict lint and diff checks passed. The Cartridge label now reflects CGB projects and explicit coding keys keep Rust report field names compatible. Independent QA result follows.

QA found no blockers or required changes. Suggested future coverage for a single tile reused as both terrain and sprite art. The tested project has disjoint ranges 0–31 and 32–71.

Verified both local release executables, paired peer hashes and the two installed project windows using disposable copies. Only the Studio executable and matching Pocket checksum changed in each installation. Added the profile to Still Playing and confirmed 13 existing game files were unchanged. These are local ad hoc builds with no signed bundle resources. Temporary evidence and backups are in /private/tmp/rgb-pal04-evidence.

## Reproduce

Set TEST_RUNNER_STUDIO_TEST_CLI to the paired Tools/bin/rgb and CARGO_NET_OFFLINE to true. Run `xcodebuild -quiet -project apps/RGBStudio/RGBStudio.xcodeproj -scheme RGBStudio -derivedDataPath "$PWD/target/Xcode" -destination 'platform=macOS,arch=arm64' CODE_SIGNING_ALLOWED=NO test`. For a focused pass select testColorEditorAndTransparency, testPaletteDetailsAndFallback and testMeasurementScope. Run `xcrun swift-format lint --strict` on the changed Swift files and `git diff --check`. Build the same scheme in a separate derived data directory with `-configuration Release CODE_SIGNING_ALLOWED=NO ENABLE_DEBUG_DYLIB=NO build`.

Completed at 2026-12-29 04:35:42 UTC. 945 seconds from the shared start. The two runs overlap. No hosted CI, merge, publication or hardware run for this follow-up.
