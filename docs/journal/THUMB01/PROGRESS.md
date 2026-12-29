# THUMB01 — Complete sprite thumbnails

Started 2026-12-29 03:41:51 UTC on task/THUMB01-sidebar-poses, based on 705819af697db07cec8177159c13bbe109312a49. macOS 27.3.1 arm64, Xcode 27.3, Swift 6.4.4, rustc 1.100.1.

The Sprites and Objects rows should preview all four quadrants of the same 16 × 16 pose as the editor. Shared tiles must refresh after edits, undo and reopen. Ordinary animation frames and standalone sprites must keep their correct previews, regardless of selection. The sidebar currently renders only the first tile and counts quadrants as animation frames. Reuse the editor's exact ordered match against the project's poses and test both paths. No game data, runtime or cartridge changes.

## Results

The regression test reproduced a first-tile thumbnail and a four-frame label for an authored pose. A four-cell strip can also be a genuine animation. The library now resolves the exact ordered tile range once per sprite and uses that index for the editor, object definitions, instances and sprite rows. The canvas and previews share the pose pixel mapping. Real animations retain their frame label and single-frame preview. A 16-point drawing fits inside the existing 18-point slot on whole points.

Both rows matched all 256 pixels assembled independently from the four original quadrants in a temporary copy of the reported project. The local snapshot harness initially exceeded Swift's type-check time. Explicit loops fixed the harness, then both tests passed. Removed the local harness and retained the fixture-based regression for partial and complete matches, animation, editing, undo, reopening and switching to an independent sprite. No private assets committed.

After an interrupted desktop session, rechecked the working tree, release output and capture before resuming. Studio passed 32 tests with one thread-priority warning and one unrelated skip for the private isolated repair fixture. The release build uses the existing local linker signing configuration. The original and rebuilt bundles both lack a resource seal. The standalone executable passed codesign verification. Replaced the Studio executable and its peer checksum in Pocket under /Applications/RGB, retaining a backup, checking both peer digests and comparing all 39 files. The game, project-local editor and running sessions were left intact. Relaunch the Applications version to load the new executable.

### Reproduction

Run from this branch on macOS with the paired CLI available.

- `TEST_RUNNER_STUDIO_TEST_CLI=/Applications/RGB/Tools/bin/rgb CARGO_NET_OFFLINE=true xcodebuild -quiet -project apps/RGBStudio/RGBStudio.xcodeproj -scheme RGBStudio -derivedDataPath "$PWD/target/Xcode" -destination 'platform=macOS,arch=arm64' CODE_SIGNING_ALLOWED=NO test`. For the focused check add `-only-testing:RGBStudioTests/StudioTests/testLinkedTilePoses`.
- `xcrun swift-format lint --strict apps/RGBStudio/RGBStudio/{Authoring,Library,Navigator}.swift apps/RGBStudio/Tests/StudioTests.swift` and `git diff --check` passed.
- `CARGO_NET_OFFLINE=true xcodebuild -quiet -project apps/RGBStudio/RGBStudio.xcodeproj -scheme RGBStudio -configuration Release -destination 'platform=macOS,arch=arm64' -derivedDataPath "$PWD/target/ReleaseXcode" CODE_SIGNING_ALLOWED=NO ENABLE_DEBUG_DYLIB=NO build`.

Completed local verification at 2026-12-29 03:51:52 UTC, 601 seconds elapsed. No human intervention or upstream code. See [run.json](run.json) for measurements and checksums. Local evidence and backup in /private/tmp/rgb-thumb01-evidence are temporary. Independent integration review and hosted CI remain outstanding before merge. No external publication.
