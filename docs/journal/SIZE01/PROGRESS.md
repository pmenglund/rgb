# SIZE01 — Creating individual sprites and sized rooms

2026-12-29 03:01:32 UTC. The Sprites add menu needs a blank single-image option with explicit pixel dimensions alongside sheet import. New Room should offer tile dimensions and an editable default of 20 × 18. Preserve project folders, undo, reopen, export, existing games and the 16 × 16 shared-pose workflow. Check that actual canvases and cartridge geometry match the selection. Baseline ab18da7 on task/SIZE01-studio-creation. macOS 27.3.1 arm64, Xcode 27.3, Swift 6.4.4, Cargo and rustc 1.100.1. The library and existing drawing canvas can support individual artwork without consuming the limited shared tile bank until explicitly assigned. Room creation depends on matching the v3 compiler and project runtime.

## Implementation and evidence

The owner chose smaller and larger scrolling rooms alongside the original default. Studio displays 3–32 tiles along each axis. Smaller axes use wall padding up to one screen. The template scrolls in tile steps, uses world positions for rules and saves, and projects live selection into a 20 × 18 viewport. The compiler puts offsets and dimensions in reserved slot bytes only for projects with scrolling rooms. The 16 KiB combined map and dialogue limit remains in force.

Sprites have a separate editable project asset, four shades, PNG export and explicit copying of 8 × 8 cells to existing game tile roles. Width and height follow the frame exporter, with a 16 × 16 default. Creation selects the result, honors folders, and supports undo, redo and reopen. The first scrolling room can upgrade byte-matched starter code as part of the same draft. Customized files stay intact. The three regression fixtures are exact MIT repository sources from ab18da7b8db8504e664f5461b624ae1309172876, preserved with their notices. Fixtures objects-game, objects-compiler and objects-display correspond to examples/pressure-plate-rom/templates/objects/src/game.rs (World and Room), tools/rom/src/studio.rs (compile) and crates/rgb-game/src/lib.rs (Screen), respectively. No third-party logic was added.

QA asked for unconditional migration coverage, battery and dialogue checks at the scroll boundary and mixed-axis play. Added all three. The longer replay exposed a one-update difference on entry to the bridge. Avoiding stationary camera work alone left it reproducible at step 24. Streaming complete rows during LCD-off loading fixed it with identical test inputs and expectations. The packaged game passed the original smoke route, the 29-step route on the native emulator and PyBoy, all 3,072 rule checks, and the production and inspection reset, camera and dialogue assertions. Save state restores to (30,30) and the camera to pixel (96,112). The first exploratory map moved the starter door, making the existing smoke route inapplicable. The permanent scenario instead adds another door, retaining the original route.

Run from the task worktree with the pinned offline toolchains.

- Build a new matched package with `sh tools/studio/build-mac.sh "$PWD/target/kit-name"`.
- Run `RGB_STUDIO_TARGET_CLI="$PWD/target/kit-name/Tools/bin/rgb" sh tools/studio/verify.sh` for the editor, shared framework, crash recovery, Rust authoring and gameplay scenarios. The migration test builds the upgraded game when the target command is available.
- Run `cargo test -p rgb-game --locked --offline`, `cargo test --manifest-path tools/native/Cargo.toml --locked --offline`, formatting and Clippy. Run Pocket's Xcode scheme with TEST_RUNNER_RGB_POCKET_FIXTURES pointing at prepared Pocket fixtures.
- For UI captures, pass an empty directory in TEST_RUNNER_STUDIO_UI_EVIDENCE to the Studio scheme and select StudioTests/testCreationLayout.

## Final verification and delivery

The full offline Studio verification passed all five starter suites with the fresh release CLI. Studio passed 32 tests, StudioKit 11 and Pocket 12. The separate isolated repair test requires private door builds and a Linux preview image and was skipped. Xcode recorded one Studio and three Pocket thread priority warnings. The SDK and native suites passed 17 and 53 tests respectively. Changed Swift files passed strict lint after preserving the game_update wire key with CodingKeys. Rust formatting and Clippy passed.

The review-qa recheck found no blocking issues. Its final suggestion added testScrollingRooms to the packaged CLI selection in .github/scripts/clean_install.py. The verify_studio_install function passed all four tests locally against the installed command and a freshly replayed 214-step relay-rules fixture. This exercised the macOS Studio portion of the clean-install job. Hosted CI and integration remain unrun for this local branch.

The matched Studio, Pocket and Tools were installed in /Applications/RGB after a verified backup. Rechecked all 320 installed files and links. The installed Studio window opened the library demo and showed New Sprite with both editable fields set to 16. No edits to the demo or the custom Still Playing project. Local logs, captures and rollback archive are under /private/tmp/rgb-size01-evidence and subject to temporary storage cleanup. See [evidence.json](evidence.json) for digests. No external publication or hardware run.

Finished local checks 2026-12-29 03:36:59 UTC. Elapsed 35 min 27 s. Active time and token counts unavailable. The only design clarification was the owner's choice of smaller, default and scrolling rooms.
