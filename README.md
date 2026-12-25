# RGB — Rust Game Boy

RGB aims to make the ModRetro Chromatic a Rust and Cargo game-development target. The pilot compares a Rust port with the GBVM shipped by GB Studio 4.3.3. Follow each active step from the [pilot backlog](PILOT.md). [Intent](INTENT.md) · [Architecture](ARCHITECTURE.md) · [F01 progress](docs/journal/F01/PROGRESS.md)

## Try the native Rust CLI

From a checkout, build the [native command](tools/native/README.md) and make it available in this terminal.

```sh
cargo build --locked --release --manifest-path tools/native/Cargo.toml
export PATH="$PWD/tools/native/target/release:$PATH"
rgb setup
rgb doctor
rgb new --template relay beacon
cd beacon
rgb test
rgb edit
```

The native CLI runs the editor, debugger, recorder and tests in Rust. Use `rgb setup --pyboy` and `rgb test --compare` for an independent check. On Linux the native player uses SDL2. On macOS it opens RGB Pocket. The source release below uses the original CLI and its PyBoy test runner.

## Install from a source release

The public package is `rgb-source.tar.gz`. Verify it against the trusted release checksum before extracting into an empty directory. Run `python3 -IB rgb/install.py`, then `~/.local/bin/rgb setup --pyboy` and `~/.local/bin/rgb doctor --pyboy`. [Host requirements and first game](docs/SOURCE_INSTALL.md)

The [release workflow](.github/workflows/release.yml) builds the source archive twice from a tested main merge and compares the bytes. It checks the installer and generator before publication. The repository owner can run it with a new version such as `v1.0.0`. Leave **Publish** off to inspect the artifact. Public releases exclude native tools, cartridges and the startup logo. Build the same package locally with `python3 -B tools/package-rgb.py --source target/dist`.

## Install from a local archive

A trusted local RGB archive contains the CLI, project generator, all five templates, the pinned native `cargo-gb` packager and the sources needed by setup. No RGB clone is needed on the destination computer. The archives are for local testing while the [startup logo redistribution question](THIRD_PARTY_NOTICES.md) remains open.

Verify the archive against a trusted SHA-256 before extracting it in an empty directory. Use the matching filename for your machine.

```sh
# Apple Silicon macOS
tar -xzf rgb-aarch64-apple-darwin.tar.gz
# On x86-64 Linux use rgb-x86_64-unknown-linux-gnu.tar.gz instead.
python3 -IB rgb/install.py
~/.local/bin/rgb setup
~/.local/bin/rgb doctor
```

The installer verifies the bundled files and refuses to replace an existing command. Use `~/.local/bin/rgb` if that directory is outside your PATH. The archive installation looks for games in `~/RGB Games` by default. Set `RGB_GAMES_DIR` to reuse another library. It shares managed development tools with checkout installs. The first setup still needs the prerequisites below and network access for uncached dependencies.

To make a local archive on each supported host, run `python3 -B tools/package-rgb.py target/dist` from a trusted RGB checkout. Keep the printed SHA-256 with your local build record.

## Set up game development

On Apple Silicon macOS or x86-64 Linux, run these commands from the RGB checkout. If you already have the [short command](tools/chromatic/README.md#load-a-game-from-the-terminal), use `rgb` in place of `tools/rgb`.

```sh
tools/rgb setup
tools/rgb doctor
```

Install Rust and Cargo 1.89 or later, Git, a native linker, Python 3, curl, jq and shasum. Setup reuses installed tools under `~/.local/share/rgb/sm83`. On a new installation it downloads the SM83 compiler and LLVM utilities for your host. It checks the [pinned size and SHA-256](reference/prebuilt.json) before extraction, verifies the compiler and keeps the archive in `downloads/` for reuse. The compiler licenses are in `rust-z80/notices/`. Setup from a checkout builds the pinned `cargo-gb` packager and fetches locked dependencies for games and the Rust ROM tools.

Use `tools/rgb setup --from-source` to build a missing compiler from the [pinned sources](reference/rust-target.json) instead. This also needs a C/C++ toolchain, CMake and Ninja. [Manual bootstrap details](docs/journal/T01/BUILD.md)

- **macOS** — Setup uses an existing RGB Pocket app under `~/Applications` or `/Applications`, or builds a private copy with Xcode and [Pocket’s host Rust toolchain](apps/RGBPocket/README.md). Run `tools/rgb setup --pyboy` to add independent replay tests.
- **Linux** — Setup creates a private PyBoy environment from [hash-pinned wheels](tools/emulator-requirements.txt). Install Python 3.13 with venv support.

Run `tools/rgb setup --offline` to use an installed or cached compiler, existing packager and player, and cached Cargo dependencies. If a pin or checksum fails, inspect the reported installation before moving it aside and rerunning setup. RGB leaves shell profiles alone. New starters and target tasks select the tools for each build, preserving a pinned compiler already on PATH and explicit `RGB_LLVM_BIN`, `RGB_EMULATOR_PYTHON` and `RGB_POCKET_APP` settings. Host builds keep using the host compiler.

Use a trusted checkout and inspect any pre-existing installation before first setup. Setup records local hashes for the managed compiler, packager, LLVM tools and player entry points in `~/.config/rgb/sm83.json`. Later builds check for changes before using them. This detects local changes after setup and does not authenticate the original build. If you intentionally replace a recorded tool, verify the replacement and move the old record aside before rerunning setup.

`tools/rgb doctor` checks the development environment without downloading tools or accessing a cartridge. Use `--json` for scripts, `--pyboy` to require the independent player on macOS, or `--hardware` for the original USB, loader and image checks.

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

Choose a starting point with `rgb new my-game --template blank`, `--template top-down`, `--template platformer`, `--template dungeon` or `--template relay`. The default is the top-down Pressure Plate puzzle. Blank gives you an empty room with directional movement. In Platformer, hold Left or Right to run and press A to jump.

For **[Beacon Shift](examples/pressure-plate-rom/templates/relay/README.md)**, start with `rgb new --template relay beacon`. Enter `beacon` and run `rgb edit`. Connect ten lighthouse decks, place switches and sentries, draw sprites, adjust animation timing and script the keeper's quest. Run `rgb dev` alongside the editor. The top lamps show your current power and the bottom lamps show the goal. Press A on a switch to change the circuit.

New starters support these tools.

| Command | What to try |
| --- | --- |
| `rgb record crossing` | Play, pause, add a checkpoint and save a new `tests/crossing.json` with state and screenshot assertions. Run `rgb setup --pyboy` for independent replay. |
| `rgb test tests/crossing.json` | Replay the recorded route with the same test clock, including room transitions. |
| `rgb debug` | Step frames in the RGB Pocket core, break on a game variable, inspect registers and browse memory in a local web page. |
| `rgb stats --frames 300 --json` | Measure a production build. `rgb build` also prints a 120-frame summary. Static RAM excludes the stack. Sprite and timing peaks reflect the sampled frames. |

Existing projects retain their original launchers and data formats. The new world and pixel tools use the relay template's `assets/studio.json`. For other templates, run `rgb edit` inside a game to paint a room in your browser. Choose **Fill** for a connected area or right-click a tile to sample it. In a new dungeon, pick an object and click its new position. **Save room** updates the room JSON. Use `rgb edit --no-open` to print the private local URL. Keep the terminal running and press Ctrl-C to close the editor.

Run `rgb dev` in a second terminal inside the game. Save a Rust file, project setting, map or PNG to rebuild and restart the player. If the build fails, the last working player stays open. Fix the error and save again. Press Ctrl-C to stop. Use `rgb dev --pyboy` to select PyBoy on macOS.

For the three single-room starters, edit the 20×18 map in `assets/rooms/start.json`, the 64×8 tile strip in `assets/tiles.png` and the 8×8 player in `assets/player.png`. RGB compiles them to Game Boy tile data on each build. [Map format and controls](examples/pressure-plate-rom/templates/authoring.md)

Try **[Ember Vault](examples/pressure-plate-rom/templates/dungeon/README.md)** for a three-room adventure. Take the west door, dodge the bat, bring the key east and press A at the chest. The project includes the [allocation-free Rust SDK](crates/rgb-game/src/lib.rs), editable rooms, hardware sprites, sound effects and three replay scripts. Press **Select** to save, hold **B** to see your best score and press **Start** after a win to play again. Run `rgb setup` to upgrade an older managed Mac player. Existing projects keep their own SDK and source files. [Original journal](docs/journal/P13/PROGRESS.md) · [Editor, audio, saves and distribution](docs/journal/P14/PROGRESS.md)

```sh
rgb new --template dungeon "Ember Vault"
cd "Ember Vault"
rgb play
```

After `rgb setup --pyboy`, use `rgb test` to run all scenarios in `tests/*.json` headlessly. Run `rgb test tests/smoke.json` to select one. Each script starts from a fresh inspected game. A failed assertion reports the step, frame, expected and actual values, and saves a PNG with embedded state under `target/tests/`. [Example script](examples/pressure-plate-rom/templates/top-down.test.json)

In new projects, `"expect_screenshot":"hall"` compares the frame with `tests/golden/hall.png`. A mismatch writes `failure.png` and a red `diff.png` alongside the captures. [Creating a reference](examples/pressure-plate-rom/templates/authoring.md#check-the-screen) · [Dungeon walkthrough test](examples/pressure-plate-rom/templates/dungeon/tests/smoke.json)

Hybrid cartridges use the original Game Boy (DMG) profile for playback, recording and replay, matching [RGB Pocket](compatibility/rgb-pocket/README.md#game-boy-color). Color-only cartridges select the CGB profile.

Projects carry their own test runner. To update an older starter for hybrid PyBoy playback and tests, compare and port `tools/game_inspection.py`, `tools/game_test.py` and `tools/rgb_screen.py` together from a newly generated project. For screenshot support, also compare the project's `tools/rom` sources and launcher. Preserve any local edits.

The dev and test commands leave `target/cartridge/` alone.

The directory supplies the default package name. For example, `rgb new "Moon Jump"` creates `moon-jump`. Use `--name` to choose a different package name. Change the four fields in `rgb.toml` to rename the game, set its cartridge title, choose an output filename or select the hardware. The starter above builds `target/cartridge/my-game.gb`. [Project settings](examples/pressure-plate-rom/starter-guide.md#project-settings)

Run `rgb build` again after edits you want to put on a cartridge. Inside a new starter, `rgb load` previews the last successful production build and asks for confirmation before backing up and writing the device. Playing or inspecting the game leaves that copy alone. An explicit file, folder or game name still overrides the default.

Without the short command, use `tools/rgb new my-game` from this checkout and run `./play` in the new directory. The game includes its own launcher and Rust inspection tool. Build and play only projects you trust, since these commands run the project’s code.

In Pocket, choose **Game → Copy Session Path** and [attach an MCP observer](pocket/mcp/README.md) so Codex can see the game. PyBoy shares a live PNG with local Codex sessions. Use `rgb play --pyboy` for an independent check on macOS. The standalone equivalents are `./play --pyboy` and `./play --build-only` for a cartridge build.

Open `src/game.rs` in your new game and move `PLATE` from `(7, 9)` to `(7, 8)`. Close the emulator and run `rgb play` again. One press of Right now opens the door. For an independent replay of the original and edited game, run `tools/rgb setup --pyboy` and `cargo xtask verify-starter` from RGB. [Starter guide](examples/pressure-plate-rom/starter-guide.md)

In a generated game, `rgb play --inspect` also exposes the player coordinates and door state. Ask Codex whether the door’s appearance matches its internal latch. The starter verification includes the normal and deliberately missed redraw. Declare your own inspectable values in the starter’s `src/inspect_fields.rs`. The key pickup example verifies inventory before pickup and after returning to the starting tile. Run these experiments with `cargo xtask verify-game-state`. [Paired captures](docs/journal/P05/PROGRESS.md)

### Verify the build tools

[The Rust host tools](tools/rom/src) compile room tiles, Raven scenery and the Arcade menu, package ROMs and bind inspection data to linked games. They build offline in a separate Cargo workspace. Python remains in the CLI, managed-tool checks, PyBoy and independent verification. After `rgb setup --pyboy`, run `cargo xtask verify-rom-tools` for byte comparisons with the Python reference tools and `cargo xtask verify-starter` to test a moved game.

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
