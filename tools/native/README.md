# Native RGB command

Run `tools/rgb install` from a checkout or verified source archive. Use `tools/rgb install --upgrade` to switch a managed Python or Rust installation and keep the previous version. Use `~/.local/bin/rgb` if the command is outside your PATH. The checkout launcher `tools/rgb` builds the Rust command on demand.

Use `rgb doctor --json`, `rgb setup --offline`, `rgb new --template dungeon my-game`, then run `rgb test`, `rgb play`, `rgb edit`, `rgb dev` or `rgb build` inside my-game. Omit --offline on first setup when the pinned compiler archive and Cargo inputs have not been cached. The optional --from-source bootstrap needs Git, Python, CMake, Ninja and a C/C++ toolchain. On macOS, RGB Pocket still uses Xcode and the current Swift UI. Linux uses PyBoy by default. Set `RGB_LINUX_PLAYER=sdl` for setup, doctor and play to use the native Linux player with the system SDL2 runtime. In that player, move with arrows, use X and Z for A and B, Return for Start and Backspace for Select. Esc closes the player. A completed 8 KiB battery transaction is saved beside the ROM. Inspection and test runs are isolated from saves.

Generated `./play` checks `RGB_CLI`, then `~/.local/bin/rgb`, then PATH. It accepts --preview, --build-only, --inspect, --test and --pyboy. Use `./play --test --rules --json` for relay doors and optional game-owned `tests/rules/expectations.json` cases. The previous script is retained as ./play-legacy. Existing games keep their original ./play. Run native rgb inside them to use the new implementation. Only build and play trusted projects. Cargo builds can execute project code.

Use `rgb doctor --json` to inspect `cli.executable`, `cli.path`, `cli.path_matches` and `cli.rule_expectations`. A wrapper can delegate to this executable even when the paths differ. Discovery never executes alternate commands. If a login shell selects an older CLI, set `RGB_CLI` to the absolute native executable and invoke `"$RGB_CLI"` directly.

The default tests use rgb-emulator. Run `rgb setup --pyboy` to enable `rgb test --pyboy`, `rgb play --pyboy` and `rgb test --compare`. Comparison checks the exact pixels and fields of both implementations at every observation. Color-only cartridges expand RGB555 to eight bits per channel in both emulators. Their shades differ from DMG images. Keep separate reviewed screenshots for each target. Golden mismatches leave failure.png and diff.png under target/tests/SCENARIO. No test updates golden images.

## Beacon Shift and Studio

Create the lighthouse puzzle with `rgb new --template relay beacon` and enter `beacon`. Use `rgb edit` to link decks, draw animation frames, set spawn points and edit the keeper’s quest. Run `rgb dev` in another terminal for live preview. The editor, recorder and debugger use a local browser. Keep the session URL private.

Run `rgb debug` to break on a game variable or step a frame. Use `rgb record crossing` to play, mark checkpoints and save a new test. Replay it with `rgb test tests/crossing.json`. The Rust CLI runs all of these commands without Python. For an independent replay, add `--compare` after installing PyBoy. Run `rgb stats --frames 300 --json` to measure a production build. The sampled peak sprite count and frame duration depend on what happens during those frames.

## Scenario budgets

`rgb stats --scenario tests/smoke.json --json` runs assertions and outputs the same measurements that `rgb test` saves under `target/tests/smoke/stats.json`. Use the inspected build for repeatable comparisons. Sampling starts after boot. `rgb stats --frames 300` still measures an idle production build.

Put a nonempty JSON object of integer limits in the project root as `budgets.json`. Limits apply to each script. Use `--compare` to run PyBoy alongside the native measurements. The standalone `--pyboy` runner cannot enforce budgets and rejects that combination. `stats` reports the numbers even when over budget.

| Key | Measurement |
| --- | --- |
| `rom`, `static_wram`, `cartridge` | Fixed bank extent including gaps, linked WRAM without stack, and padded cartridge bytes |
| `frames`, `missed` | Script ticks and ticks without a completed picture |
| `longest`, `stretched` | Maximum cycles between pictures and intervals over 70,224 cycles, including a pending interval at the end |
| `sprites`, `line` | Peak vertically visible objects and peak objects competing on a scanline, including offscreen X |
| `sampled_min_sp` | Minimum permitted sampled stack pointer address. All other limits are maxima. |

Sprite and stack samples are snapshots at picture boundaries and the final tick. They can miss shorter peaks. LCD-off room loads can take several ticks. Budget the scenarios you ship, including transitions.

## Export a game

Run `rgb export` or `rgb export my-game.zip` inside a trusted project with `rgb.toml`. The output directory must exist after the build. RGB refuses existing files. Edit `PLAY.md` to supply player instructions. Older games without this file get a short generic guide. The archive contains the verified production ROM, `game.json`, `preview.png` from the 60th completed picture with fresh RAM, instructions, notices, licenses and a `SHA256SUMS` list. Extract into an empty folder and run `shasum -a 256 -c SHA256SUMS` there. The checksums detect accidental changes. Verify the package source separately. The command does not publish anything. Review redistribution rights first, including the startup logo described in THIRD_PARTY_NOTICES.md.

## Local distribution

Run `rgb package --source OUT` or `rgb package --offline OUT` for an archive and its SHA-256. Verify that digest against a trusted value before extracting or running any bundle. From the extracted rgb directory, use `bin/rgb install` for a host bundle or `tools/rgb install` for a source bundle. The default prefix is ~/.local. Set --prefix to install elsewhere. Use `RGB_CLI` to point a game launcher at a custom installation. Host bundles contain the pinned cargo-gb. Source installs build it during setup. The installer verifies the bundle manifest, stages a private copy and requires `--upgrade` to switch versions. The manifest alone cannot authenticate its source.

## Cartridge safety

Use `rgb load --dry-run` after building. This reads the production receipt without running project code. Flash and restore-save default to previews. Live commands interrupt playback. See tools/chromatic/README.md for prerequisites, mandatory owner approval, backup and recovery. Hardware verification of this port remains pending. Never use a cartridge to run the test suite.

## Integrity and editing

New native setups record a full sysroot and LLVM tool digest in ~/.config/rgb/sm83-native.sha256 after the pinned installation succeeds. The old sm83.json receipt remains readable by existing games. Legacy installations with valid receipts stay usable with a warning about target libraries. An unrecorded managed compiler requires a verified reinstall or `rgb setup --adopt-sha256 DIGEST`. Use a digest from a separately trusted native setup with identical compiler files. Never compute the approval from the copy being checked. A receipt protects against later changes only while the receipt itself remains trusted.

The editor serializes saves across native instances, checks the room revision again before atomic replacement and rejects stale edits. An unrelated process that ignores directory locks can still write between the last check and replacement. Avoid simultaneous edits to one room in different programs.

## Verification and extension points

From tools/native run `cargo fmt --check`, `cargo clippy --all-targets --locked --offline -- -D warnings` and `cargo test --locked --offline` after fetching locked dependencies. Integration tests use loopback and the system SDL2 runtime with dummy drivers. No USB session is required. For a real project check, create each of blank, platformer, top-down, camera, dungeon, guards, layers, relay and relay-rules with `rgb new --template TEMPLATE DIRECTORY` and run `rgb test --compare` in it.

New commands can extend the typed Task dispatcher. project::build returns the preview or inspected ROM path. scenario::Layout reads the inspection ABI, and scenario::machine, tick and png support other observers. Template selection goes through the existing starter generator. The same editor.html and editor.js are compiled into the binary. Update distribution.txt for new package inputs. See the P15 journal for evidence and release constraints.
