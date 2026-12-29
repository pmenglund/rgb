# INK05 · Direct sprite editing

Started 2026-12-29 04:36:06 UTC from 2ac1f8b4c7697bf646d15e09943708d9e4dfe412. macOS 27.3.1 arm64, Xcode 27.3, Swift 6.4.4 and rustc 1.100.1.

Manual drawing should immediately update the draft with one undo step per stroke and no modal diff. Keep generated proposals separate. Let the author choose a custom Game Boy Color swatch, see the shared scope and preview before committing. Preserve transparent sprite slot zero and the native four indices. Verify save, undo, conflict protection, Play input bytes, supported sharing, and clean launch of each local installation. Use disposable copies for all color and art changes.

The previous editor sends drawing to pending review, and palette bytes are loaded only once. Reuse the existing indexed renderer, revision cache, undo stack and transactional save. Next action is to exercise manual direct drawing and real palette changes.

## Outcome

Pencil, connected Fill, Pick and rectangular Select work on the existing indexed data. Hand drawing changes the draft once per stroke. Generated edits keep proposal review. Edit Color previews presets, RGB555 controls or hex input in the editor. The picker describes shared artwork, respects object transparency and writes the existing palette bank only on Save. Monochrome assets retain fixed shades.

The local suite passed 41 tests with 0 failures, 1 skip and 1 runtime warnings. The isolated repair test needs the private door and Linux VM. The test receipts record Xcode thread warnings. The updated eight focused tests ran after the additional review coverage. Swift formatting, strict lint and diff checks passed.

In a disposable Still Playing project, the seven focused checks passed. They included an editor capture, a single click and a 16-pixel drag through the hit-tested native surface, a preset picked through the color popover, one-step undo, Save and reopen, and a Play input check. Synthetic window-level gesture delivery had failed, so pointer coverage targets the view returned by hit testing. Original project files match the restored copy. The test never saved to the user's project.

Independent review-qa found a coverage gap in tool transitions and popover cancellation. Added permanent tests for Select, bounded Fill, Escape, Pick, Cancel and Use Color. Both eight-test groups passed and the reviewer confirmed the gap closed with no outstanding findings.

Verified both installed editors by opening project copies. Only the editor executable and its matching hash inside Pocket changed in each installation. Code and assets for the user game were not published. Internal references are ArtCanvas, Project.artChange, Ink.rgb, SaveTransaction and BuildInputs at the branch baseline, MIT. No upstream code imported.

## Reproduce

Set TEST_RUNNER_STUDIO_TEST_CLI to the paired Tools/bin/rgb and CARGO_NET_OFFLINE to true. Run `xcodebuild -quiet -project apps/RGBStudio/RGBStudio.xcodeproj -scheme RGBStudio -destination 'platform=macOS,arch=arm64' CODE_SIGNING_ALLOWED=NO test`. Open an Objects game with a color profile, draw a stroke, undo, pick an opaque color, choose Edit Color, preview a new swatch and use it, save, reopen, and verify the shared palette in the sidebar. Run `xcrun swift-format lint --strict` on the changed Swift sources and `git diff --check`.

Completed at 2026-12-29 05:01:41 UTC. 1535 seconds from the shared start, with overlapping runs. Local builds only. No hosted CI, integration or public release.
