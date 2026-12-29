# RGB — Rust Game Boy

RGB aims to make the ModRetro Chromatic a Rust and Cargo game-development target. The pilot compares a Rust port with the GBVM shipped by GB Studio 4.3.3. Follow each active step from the [pilot backlog](PILOT.md). [Intent](INTENT.md) · [Architecture](ARCHITECTURE.md) · [F01 progress](docs/journal/F01/PROGRESS.md)

## Set up game development

Install Git, Rust and Cargo. On Apple Silicon macOS use Xcode and [Pocket’s Rust version](pocket/rust-toolchain.toml). On x86-64 Linux use Rust 1.89+ and a native linker. Linux playback and independent verification on either platform need Python 3.13 with venv support.

Run these commands in a trusted checkout or inside a verified, extracted source archive. If an earlier RGB installer already created `~/.local/bin/rgb`, use `tools/rgb install --upgrade` for the first command. The previous version stays available and existing games keep their launchers.

```sh
tools/rgb install
~/.local/bin/rgb setup
~/.local/bin/rgb doctor
```

From the directory where you keep your games, try Beacon Shift.

```sh
~/.local/bin/rgb new --template relay beacon
cd beacon
./play --test
./play
```

The [Rust CLI](tools/native/README.md) runs the editor, debugger, recorder and gameplay tests. New launchers find the default installation without shell changes. Use `~/.local/bin/rgb` for `rgb` below if the command is outside your PATH. For checkout development use `tools/rgb` directly. It builds the Rust command on demand. For the checkout-only demo games run `tools/rgb setup` from the checkout to cache their extra dependencies.

Setup downloads the SM83 compiler and LLVM tools, checks their [pinned size and SHA-256](reference/prebuilt.json), builds the pinned cargo-gb packager and fetches locked game dependencies. The first run needs network access. Subsequent builds use the local tools. Run `rgb setup --offline` to check the cache. For a source bootstrap use `rgb setup --from-source` with Python, CMake, Ninja and a C/C++ toolchain. [Manual bootstrap](docs/journal/T01/BUILD.md)

- **macOS** opens RGB Pocket. Setup finds the app or builds it with Xcode. Run `rgb setup --pyboy` for independent replay.
- **Linux** uses a private PyBoy environment with [hash-pinned wheels](tools/emulator-requirements.txt). To use the Rust player instead, set `RGB_LINUX_PLAYER=sdl` for setup, doctor and playback and install the system SDL2 runtime.

`rgb doctor` checks local prerequisites without contacting a cartridge. Use `--json` for scripts, `--pyboy` to require independent testing or `--hardware` for USB and loader diagnostics. Managed tools live in `~/.local/share/rgb/sm83`. Setup records integrity checks under `~/.config/rgb`. Investigate unexpected changes before reinstalling. [Older compiler receipts and overrides](tools/native/README.md#integrity-and-editing)

## Install from a source release

Verify `rgb-source.tar.gz` against the trusted release checksum **before extraction** into an empty directory. Follow the [installation and upgrade guide](docs/SOURCE_INSTALL.md). Build a local copy from a checkout with `tools/rgb package --source target/dist`.

The [release workflow](.github/workflows/release.yml) checks Foundation, RGB Pocket and Native RGB on the merged PR and the applicable checks on main. It compares two builds of the source archive and exercises the extracted installer. Leave **Publish** off to inspect the result. Public packages exclude compiled tools and cartridges.

## Install from a local archive

For a local host bundle run `tools/rgb package target/dist` on the target machine. Verify the SHA-256 before extracting into an empty directory. Run `bin/rgb install` inside the extracted directory, followed by setup and doctor as above. This bundle includes cargo-gb. Keep host bundles and ROMs local pending [distribution review](THIRD_PARTY_NOTICES.md).

## Chromatic cartridges

Outside a starter, run `tools/rgb load` to select a local game, `tools/rgb load ~/Downloads/ROMs` to browse a directory, or `tools/rgb load starforge` to choose by name. Review the selected file before confirming installation. RGB backs up the current game and save by default. Use `rgb load games --no-backup` to skip that copy for one load. Add `--dry-run` to preview offline. [Install the short `rgb` command, check USB, and restore backups](tools/chromatic/README.md)

## Play RGB Arcade

Choose **The Lost Raven**, **Pressure Plate** or **Lantern Room** from one Game Boy Color cartridge. After [setup](#set-up-game-development), run the following command.

```sh
cargo xtask multicart lost-raven pressure-plate lantern-room
```

Open `target/multicart/rgb-multicart.gbc` in RGB Pocket. Press Up or Down to choose a game and release A or Start to launch it. Hold Select and Start for about half a second and release both to return. On macOS, run `cargo xtask multicart --play --inspect --save lost-raven pressure-plate lantern-room` to launch in Pocket with named MCP fields and battery saves. Hold Space and Return to return to the menu. Supply any two or three distinct game IDs in menu order. [Build, verify and play RGB Arcade](examples/multicart-rom/README.md)

## Play The Lost Raven

Odin has lost a raven. Cross three realms with Huginn, light the beacon and listen for Muninn’s reply. Each of the six optional runes adds to the score. After [setup](#set-up-game-development), run `cargo xtask lost-raven` and open `target/lost-raven/lost-raven.gbc` in RGB Pocket on macOS or PyBoy on Linux. [Controls, build and verification](examples/lost-raven-rom/README.md)

## GBVM instruction coverage

The extended Rust runtime implements all 134 instructions defined by GB Studio 4.3.3. Emulator tests compare each instruction with the pinned C implementation. The host tests cover 131 instructions, and the target executes the three that call cartridge-supplied SM83 code. [Instruction coverage](docs/journal/V03/coverage.json) · [Validation and reproduction](docs/journal/V03/PROGRESS.md)

## Pilot results

[**GBVM benchmarks · Rust vs C**](docs/GBVM-BENCHMARKS.md) compares game frames, memory and individual operations. The compact Rust VM used 27.3% fewer cycles than C for the copy script and 29.4% fewer for the stack script. The extended Rust VM used 2.34× to 3.84× the C cycles across 15 workloads, with every pass and individual operation below 4× C.

The compact Rust VM matches all 66 C replay frames. Lantern activation uses 6,292 active cycles. Copying eight words takes 28,784 cycles and pushing and popping 32 words takes 33,888. All three fit the 56,179-cycle frame budget. Run `cargo xtask verify-frame-benchmark` for both games and `cargo xtask verify-compact-benchmark` to rank instruction costs against C, and `cargo xtask verify-demo verify-benchmark verify-viability` for the game and workload measurements. [Shared frame processing](docs/journal/V09/PROGRESS.md) · [Scheduler and instruction timings](docs/journal/V10/PROGRESS.md) · [Instruction benchmark](reference/benchmark/README.md#compact-instruction-costs) · [Full-reset comparison](docs/journal/B02/METHOD.md)

Physical Chromatic and Cloud verification are pending. The historical `cargo xtask verify-pilot` and `cargo xtask verify-profile` commands reproduce the original pre-optimization results from local Git history. [Results and footage](docs/journal/I01/RESULTS.md) · [Compatibility](docs/journal/I01/DASHBOARD.md) · [Time and tokens](docs/journal/I01/EFFORT.md)

## Play in RGB Pocket

[Shared engine performance](docs/journal/RP12/PROGRESS.md) compares CPU time and peak memory across five games.

On macOS with Xcode and the [Pocket host toolchain](apps/RGBPocket/README.md),
build the Release app and open a local ROM with `cargo xtask pocket <rom>`. For
example, after [preparing the fixtures](compatibility/rgb-pocket/README.md),
run the following from the repository root.

```sh
cargo xtask pocket target/rgb-pocket/fixtures/lantern-room.gb
```

Each launch opens a new instance. Use **File → Open Cartridge** to switch
games in the same window. Play with the arrow keys, X and Z, Space and
Return. To inspect a running game, copy
the session path from the Game menu and [attach a local MCP observer](pocket/mcp/README.md).
The player decides when to grant and reclaim control.

Run `cargo xtask verify-pocket` with the [prepared fixtures and host tools](compatibility/rgb-pocket/README.md).
It runs the scripted player offline, including both versions of the
Pressure Plate door and a replay of each recording.

## Play Lantern Room

Build the Rust demo with `cargo xtask demo` using the pinned SM83 toolchain. Open `target/p01/rust/lantern-room.gb` in RGB Pocket on macOS or PyBoy on Linux. Move with the directional pad and press A beside the lantern to light it. [Setup and game source](examples/demo-rom/README.md) · [C and Rust replay](docs/journal/P01/PROGRESS.md)

## Create your own Rust game

With the [short command](tools/chromatic/README.md#load-a-game-from-the-terminal) installed, create a standalone copy of Pressure Plate. New games open in **RGB Pocket on macOS** and **PyBoy on Linux**. Close the game between launches.

```sh
rgb setup
rgb new my-game
cd my-game
rgb build
rgb play
rgb play --inspect
rgb load --dry-run
```

Choose a starting point with `rgb new my-game --template blank`, `--template top-down`, `--template platformer`, `--template camera`, `--template dungeon`, `--template guards`, `--template layers`, `--template relay` or `--template relay-rules`. The default is the top-down Pressure Plate puzzle. Blank gives you an empty room with directional movement. In Platformer, hold Left or Right to run and press A to jump.

For **[Crossroads](examples/pressure-plate-rom/templates/camera/README.md)**, run `rgb new --template camera crossroads`, then `cd crossroads` and `rgb play`. Hold two directions to walk diagonally across four connected sections. The 16×16 character uses four hardware sprites and a separate 8×8 collision box. Open **Sprites** in RGB Studio to paint, resize and animate complete poses, or choose **Edit character** in `rgb edit` to paint them in a browser. The SDK follows your character one pixel at a time, stops at the map edges and can also pan to a destination.

For **[Beacon Shift](examples/pressure-plate-rom/templates/relay/README.md)**, start with `rgb new --template relay beacon`. Enter `beacon` and run `rgb edit`. Connect ten lighthouse decks, place switches and sentries, draw sprites, adjust animation timing and script the keeper's quest. Run `rgb dev` alongside the editor. The top lamps show your current power and the bottom lamps show the goal. Press A on a switch to change the circuit.

For the same game with **[typed Rust rules](examples/pressure-plate-rom/templates/relay-rules/rules.md)**, run `rgb new --template relay-rules tower`. In `tower`, run `rgb build` and edit `src/rules.rs`. The Dock lesson adds a room-specific door condition and the Lens lesson changes a single reaction. Choose **Test Rules** in Studio or run `rgb test --rules` on either relay starter to compare every door’s tile and destination across all lamp states. Add [expected gates, keeper grants and sounds](examples/pressure-plate-rom/templates/relay/README.md#check-the-intended-behavior) to `tests/rules/expectations.json` to check the intended behavior too. Run `cargo test --offline --locked --manifest-path host/Cargo.toml` in the rules starter to verify sound commands and `rgb test --compare` to replay the game in both emulators.

New starters support these tools.

| Command | What to try |
| --- | --- |
| `rgb record crossing` | Play, pause, add a checkpoint and save a new `tests/crossing.json` with state and screenshot assertions. Run `rgb setup --pyboy` for independent replay. |
| `rgb test tests/crossing.json` | Replay the recorded route with the same test clock, including room transitions. |
| `rgb debug` | Step frames in the RGB Pocket core, break on a game variable, inspect registers and browse memory in a local web page. |
| `rgb stats --frames 300 --json` | Measure a production build. `rgb build` also prints a 120-frame summary. Static RAM excludes the stack. Sprite and timing peaks reflect the sampled frames. |
| `rgb stats --scenario tests/smoke.json --json` | Replay a real test and inspect peak frame time, sprite pressure and memory use. |
| `rgb export target/game.zip` | Build a local game package with a preview, instructions, metadata, notices and checksums. |

**RGB Studio** opens with `rgb edit` in all nine templates. In a dungeon or single-room game, choose **Edit pixels** to change a tile, player or sprite frame. Saving artwork changes every use of that image and leaves unfinished map edits alone. Choose **Fill** for a connected area or right-click a tile to sample it. In a new dungeon, pick an object and click its new position. **Save room** updates the room JSON. Use `rgb edit --no-open` to print the private local URL. Keep the terminal running and press Ctrl-C to close the editor.

New relay games use a 64 KiB MBC5 cartridge. The fixed bank holds code, bank 1 holds artwork and bank 2 holds up to 24 rooms and 128 dialogue pages. Save IDs survive room reordering. Ember Vault uses `assets/save-layout.json` to pin its room and object order. Existing projects keep their own SDK, launcher and compiler. Run `rgb setup` to refresh the managed player and cached Rust dependencies before opening a banked game. [Save compatibility and banking](examples/pressure-plate-rom/templates/relay/README.md#build-another-deck)

Run `rgb dev` in a second terminal inside the game. Save a Rust file, project setting, map or PNG to rebuild and restart the player. If the build fails, the last working player stays open. Fix the error and save again. Press Ctrl-C to stop. Use `rgb dev --pyboy` to select PyBoy on macOS.

For the three single-room starters, edit the 20×18 map in `assets/rooms/start.json`, the 64×8 tile strip in `assets/tiles.png` and the 8×8 player in `assets/player.png`. RGB compiles them to Game Boy tile data on each build. [Map format and controls](examples/pressure-plate-rom/templates/authoring.md)

Try **[Ember Vault](examples/pressure-plate-rom/templates/dungeon/README.md)** for a three-room adventure. Take the west door, dodge the bat, bring the key east and press A at the chest. The project includes the [allocation-free Rust SDK](crates/rgb-game/src/lib.rs), editable rooms, hardware sprites, sound effects and three replay scripts. Press **Select** to save, hold **B** to see your best score and press **Start** after a win to play again. Run `rgb setup` to upgrade an older managed Mac player. Existing projects keep their own SDK and source files. [Original journal](docs/journal/P13/PROGRESS.md) · [Editor, audio, saves and distribution](docs/journal/P14/PROGRESS.md)

```sh
rgb new --template dungeon "Ember Vault"
cd "Ember Vault"
rgb play
```

Use `rgb test` to run all scenarios in `tests/*.json` headlessly. Run `rgb test tests/smoke.json` to select one. Each script starts from a fresh inspected game. A failed assertion reports the step, frame, expected and actual values, and saves a PNG with embedded state under `target/tests/`. [Example script](examples/pressure-plate-rom/templates/top-down.test.json)

To check performance in CI, create `budgets.json` beside `rgb.toml`. For example, Ember Vault can use the following limits.

```json
{"rom":11000,"static_wram":64,"line":2,"sprites":3,"longest":1050000,"missed":50}
```

Run `rgb test` or `rgb test --compare`. Each scenario writes `target/tests/<name>/stats.json` and fails if it exceeds a limit. Use `rgb stats --scenario tests/smoke.json` to investigate a failure. Scenario measurements include inspection code and LCD-off transitions. [Metric definitions and local game exports](tools/native/README.md#scenario-budgets)

Edit `PLAY.md` before running `rgb export`. The default destination is a new `target/game.zip`. Keep exports local until you have reviewed rights to the game and [startup logo](THIRD_PARTY_NOTICES.md).

In new projects, `"expect_screenshot":"hall"` compares the frame with `tests/golden/hall.png`. A mismatch writes `failure.png` and a red `diff.png` alongside the captures. [Creating a reference](examples/pressure-plate-rom/templates/authoring.md#check-the-screen) · [Dungeon walkthrough test](examples/pressure-plate-rom/templates/dungeon/tests/smoke.json)

Hybrid cartridges use the original Game Boy (DMG) profile for playback, recording and replay, matching [RGB Pocket](compatibility/rgb-pocket/README.md#game-boy-color). Color-only cartridges select the CGB profile.

Use `rgb setup --pyboy` and `rgb test --compare` for an independent check of the same observations. Projects carry their own PyBoy test runner. To update an older starter for hybrid PyBoy playback and tests, compare and port `tools/game_inspection.py`, `tools/game_test.py` and `tools/rgb_screen.py` together from a newly generated project. For screenshot support, also compare the project's `tools/rom` sources and launcher. Preserve any local edits.

The dev and test commands leave `target/cartridge/` alone.

The directory supplies the default package name. For example, `rgb new "Moon Jump"` creates `moon-jump`. Use `--name` to choose a different package name. Change the four fields in `rgb.toml` to rename the game, set its cartridge title, choose an output filename or select the hardware. The starter above builds `target/cartridge/my-game.gb`. [Project settings](examples/pressure-plate-rom/starter-guide.md#project-settings)

Run `rgb build` again after edits you want to put on a cartridge. Inside a new starter, `rgb load` previews the last successful production build and asks for confirmation before backing up and writing the device. Playing or inspecting the game leaves that copy alone. An explicit file, folder or game name still overrides the default.

For an uninstalled checkout, use `tools/rgb new my-game` and run `RGB_CLI="$PWD/tools/rgb" ./my-game/play` from the checkout. The game includes its own launcher and Rust inspection tool. Build and play only projects you trust, since these commands run the project’s code.

In Pocket, choose **Game → Copy Session Path** and [attach an MCP observer](pocket/mcp/README.md) so Codex can see the game. PyBoy shares a live PNG with local Codex sessions. Use `rgb play --pyboy` for an independent check on macOS. The standalone equivalents are `./play --pyboy` and `./play --build-only` for a cartridge build.

Open `src/game.rs` in your new game and move `PLATE` from `(7, 9)` to `(7, 8)`. Close the emulator and run `rgb play` again. One press of Right now opens the door. For an independent replay of the original and edited game, run `tools/rgb setup --pyboy` and `cargo xtask verify-starter` from RGB. [Starter guide](examples/pressure-plate-rom/starter-guide.md)

In a generated game, `rgb play --inspect` also exposes the player coordinates and door state. Ask Codex whether the door’s appearance matches its internal latch. The starter verification includes the normal and deliberately missed redraw. Declare your own inspectable values in the starter’s `src/inspect_fields.rs`. The key pickup example verifies inventory before pickup and after returning to the starting tile. Run these experiments with `cargo xtask verify-game-state`. [Paired captures](docs/journal/P05/PROGRESS.md)

### Verify the build tools

[The Rust host tools](tools/rom/src) compile room tiles, Raven scenery and the Arcade menu, package ROMs and bind inspection data to linked games. They build offline in a separate Cargo workspace. Python remains in PyBoy, legacy compatibility tools and independent verification. After `rgb setup --pyboy`, run `cargo xtask verify-rom-tools` for byte comparisons with the Python reference tools and `cargo xtask verify-starter` to test a moved game.

## Play Pressure Plate

Open a gate by stepping on its switch, then walk through to the other side. Build the standalone Rust game with `cargo xtask pressure-plate` and open `target/p02/pressure-plate.gb` in RGB Pocket on macOS or PyBoy on Linux. Run `cargo xtask verify-pressure-plate` to replay the interaction. [Play and edit the game](examples/pressure-plate-rom/README.md)

## Verify a checkout

Run `cargo xtask verify` at the repository root on Linux x86-64 or an Apple Silicon Mac. For the dependency-free Foundation checks alone, install Rust and Cargo 1.75 or later with rustfmt and Clippy, plus Python 3, jq, curl, tar and shasum. The upstream C reference build also requires GNU Make. Run `cargo xtask --help` to list project tasks. Give the build a writable temporary directory. The dependency-free Rust crate currently builds with `no_std`. V01 adds VM behavior.

The check validates the release record and license notices, checks the Rust workspace, downloads two pinned archives, verifies their SHA-256 digests and builds the upstream GBVM `test/test1` ROM. It checks the ROM digest for that host and removes the temporary inputs and output. For offline verification, set `RGB_ARCHIVE_DIR` to a directory containing `gbvm-<commit>.tar.gz` and the GBDK archive named for the host in the [reference lock](reference/lock.json).

To prepare the two inputs on a supported host, run `sh tools/verify-reference.sh --fetch-only DIRECTORY`. In hosted CI, the fetch step finishes before an unprivileged Linux container builds with networking disabled. [CI recipe](.github/workflows/foundation.yml)

This command checks compilation and linking. Emulator execution, runtime comparisons and physical Chromatic testing have separate entries in the backlog. [Foundation contracts](docs/adr/0001-foundation.md) · [Third-party notices](THIRD_PARTY_NOTICES.md)

### Pull request checks

Before merging a PR, open its **Checks** tab and confirm that **Foundation / reference** passed for the latest revision. GitHub runs the Rust workspace checks, builds the pinned C reference, replays emulator traces and checks generated programs against the C interpreter. A new commit triggers a fresh run on the proposed merge. Pushes to `main` also run the workflow.

To have GitHub block merges until CI passes, enable **Require status checks to pass before merging** for `main` and select the `reference` check from GitHub Actions. Private repositories need a GitHub plan that supports branch protection.

## Verify the Rust boot ROM

With the pinned SM83 compiler, cargo-gb and PyBoy installed, run `cargo xtask verify-target`. It compares two independent cartridge builds and tests the program's replies in a headless emulator. [Tool setup](docs/journal/T01/BUILD.md) · [T01 progress](docs/journal/T01/PROGRESS.md)

## Compare VM behavior

Run `cargo xtask verify-extended-benchmark` to compare arithmetic, branches, calls, indirect access and ROM banking with C. [Extended VM timings, ROM and stack measurements](docs/journal/V13/PROGRESS.md)

Run `cargo xtask verify-oracle` with the pinned emulator to replay the C interpreter and test fault detection. [Build and trace instructions](reference/oracle/README.md)
