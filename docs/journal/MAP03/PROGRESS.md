# MAP03 · Room guides

Start 2026-12-29 04:01:09 UTC. Baseline e34425429df439f075e0013977ab727ca95a030b.

Show which room tiles mobs can occupy and which lead to another room. Preserve the artwork, placement controls, game code and collision rules. Validate mouse and keyboard inspection, independent visibility, bounds, object changes, wide rooms and the Still Playing example.

The editor currently sees the built-in sentry and door placements. Scripted dogs, doors and lifts require optional project annotations. Use the linked world, cached library index, existing source reader and Xcode test suite. Next action is to validate the derived and annotated guides against both runtimes.

## Results

The two linked editors share their guide model and optional read-only overlay format. Amber stripes show movement, dots show valid sentry starts during placement and cyan markers show portal tiles. The status line and accessible grid value report destinations and actions. World connections include scripted arrivals. Read [the schema](../../../apps/RGBStudio/README.md#room-guides-for-custom-game-code) for coordinates and source validation.

The Still Playing project received one new editor-only file in .rgb-studio. Its local MIT sources have no Git commit available. See the hashes in [run.json](run.json). The references were src/combat.rs Dog::update lines 238–248 and Combat::tick around line 387 for dog movement, and src/game.rs Room::interact, fits and walk lines 128–278 for eight transitions. No game source, assets or snapshots are included in this commit. The normal sentry and door behavior comes from examples/pressure-plate-rom/templates/objects/src/game.rs, drone and step, at the baseline listed above, SPDX MIT.

Rendered acceptance checks used temporary game copies. Studio16 matched both roaming areas over all 92,160 Street pixels and followed each of the eight World links to its source tile. A seam between the west dog's rectangles disappeared after path normalization. The Objects editor matched valid starts to placement checks across a standard room and padded bounds. The game code, settings and project assets stayed unchanged.

The studio suite passed 35 tests with zero failures. One isolated repair case required private door builds and an offline Linux image. The standard build emitted the existing thread-priority warning in StudioTests.swift. The independent QA reviewer found no blockers. Added the suggested in-memory edit and undo assertions, then reran the three affected tests in both builds. Strict Swift lint and diff checks passed.

The local build script disables bundle signing. Full bundle resource verification reports no resource seal. The ad hoc release executables passed standalone signature verification. Verified both reciprocal peer hashes and all 39 installed files for this pair. Each build opened an editor window on a disposable project. Backups, test reports and rendered screenshots are temporary under /private/tmp/rgb-map03-evidence. Open editors were left alone.

### Reproduce

- Set TEST_RUNNER_STUDIO_TEST_CLI to the matching Tools/bin/rgb and CARGO_NET_OFFLINE to true.
- Run `xcodebuild -quiet -project apps/RGBStudio/RGBStudio.xcodeproj -scheme RGBStudio -derivedDataPath "$PWD/target/Xcode" -destination 'platform=macOS,arch=arm64' CODE_SIGNING_ALLOWED=NO test`. For a focused run add `-only-testing:RGBStudioTests/StudioTests/testObjectRoomGuides -only-testing:RGBStudioTests/StudioTests/testScriptedGuidesStaySeparateFromGameData`.
- Run `xcrun swift-format lint --strict` on the changed Swift files, then `git diff --check`. For Release use the same project and scheme with `-configuration Release CODE_SIGNING_ALLOWED=NO ENABLE_DEBUG_DYLIB=NO build` and a separate derived data directory.

Local run ended 2026-12-29 04:15:49 UTC, 880 seconds from the common start. The two runs overlap. No human interventions, hosted CI, merge, publication or hardware run for this follow-up.
