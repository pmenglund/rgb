# POSE02 — Show the full player in rooms

Started 2026-12-29 03:52:11 UTC. Branch task/POSE02-player-placement, baseline 77765c780c5b2368231f2dd8ac72b3518bd64bb9. macOS 27.3.1 arm64, Xcode 27.3, Swift 6.4.4, rustc 1.100.1.

The start marker, placement preview and world map should show the full, transparent 16 × 16 pose at room scale. Preserve ordinary 8 × 8 animations, saved tile coordinates, gameplay and editing locks. The existing room renderer draws tile 32 while the ghost reads the first tile of the sprite. Reuse the library's exact pose match and compare the editor against a disposable copy of the reported artwork.

Still Playing's local MIT source (game/src/video.rs, Display::actor, lines 263–268 and game/src/game.rs, Room::new) establishes the graphic anchor 8 pixels across and 11 down from its origin. For [9,10] the tile center is (76,84) and the visible frame starts at (68,73). This project has no Git commit. Record local file digests in the run record. Only observed coordinates are used, no game code or assets included.

## Results

The current five-room project uses the specialized Studio16 build for an 80-tile street. The system and project-local builds stay on separate branches with their own helpers and size limits. They share the same pose matching, placement, outline, world card and pointer behavior. Selecting an opaque part of the player outside the start tile selects the original start. Terrain tools and collision still operate on the grid. The original one-tile player continues to use its first frame.

A temporary capture harness reproduced the clipped player at Beach [9,10] and verified the whole pose after the fix in the room, placement preview and world view across all five rooms. The two captures with Starts disabled were byte-identical. Removed the private harness. No game assets are committed. testPlayerRoomSprite covers the ordinary animation, exact match of the second pose, quadrant order, transparency, zoom, pointer hits, move and undo. The script-only Street still disallows generic actor placement.

The full studio suite passed 33 tests. 1 unrelated isolated repair test skipped because the private door builds and Linux preview image were unavailable. Xcode reported 1 runtime warning(s). Strict Swift lint and diff checks passed. The ad hoc release executable was verified separately, then the original executable and matching Pocket checksum were backed up. Verified both peer hashes and all 39 app bundle files following installation. The running editors were left open, so relaunch is required. Local evidence and backups under /private/tmp/rgb-pose02-evidence are temporary. See [run.json](run.json).

### Reproduce

- Set TEST_RUNNER_STUDIO_TEST_CLI to the paired Tools/bin/rgb and CARGO_NET_OFFLINE to true.
- Run `xcodebuild -quiet -project apps/RGBStudio/RGBStudio.xcodeproj -scheme RGBStudio -derivedDataPath "$PWD/target/Xcode" -destination 'platform=macOS,arch=arm64' CODE_SIGNING_ALLOWED=NO test`. Add `-only-testing:RGBStudioTests/StudioTests/testPlayerRoomSprite` for a focused run.
- Run `xcrun swift-format lint --strict` on the changed Swift paths and `git diff --check`. For the release use `-configuration Release CODE_SIGNING_ALLOWED=NO ENABLE_DEBUG_DYLIB=NO build` on the same scheme with a separate derived data directory.

Completed local verification 2026-12-29 04:00:49 UTC, 518 seconds since the shared task start. The two builds overlap. No human interventions, external publication, hosted CI, integration review, merge or hardware run.
