# RGB — Rust Game Boy

RGB aims to make the ModRetro Chromatic a Rust and Cargo game-development target. The pilot compares a Rust port with the GBVM shipped by GB Studio 4.3.3. Follow each active step from the [pilot backlog](PILOT.md). [Intent](INTENT.md) · [Architecture](ARCHITECTURE.md) · [F01 progress](docs/journal/F01/PROGRESS.md)

## Chromatic cartridges

Run `tools/rgb load` to select a local game, `tools/rgb load ~/Downloads/ROMs` to browse a directory, or `tools/rgb load starforge` to choose by name. Review the selected file before confirming installation. RGB backs up the current game and save by default. Use `rgb load games --no-backup` to skip that copy for one load. Add `--dry-run` to preview offline. [Install the short `rgb` command, check USB, and restore backups](tools/chromatic/README.md)

## Play RGB Arcade

Choose **The Lost Raven**, **Pressure Plate** or **Lantern Room** from one Game Boy Color cartridge. Install the [SM83 tools](docs/journal/T01/BUILD.md) under `~/.local/share/rgb/sm83` or put them on your PATH, then run the following command.

```sh
cargo xtask multicart lost-raven pressure-plate lantern-room
```

Open `target/multicart/rgb-multicart.gbc` in RGB Pocket. Press Up or Down to choose a game and release A or Start to launch it. Hold Select and Start for about half a second and release both to return. On macOS, run `cargo xtask multicart --play --inspect --save lost-raven pressure-plate lantern-room` to launch in Pocket with named MCP fields and battery saves. Hold Space and Return to return to the menu. Supply any two or three distinct game IDs in menu order. [Build, verify and play RGB Arcade](examples/multicart-rom/README.md)

## Play The Lost Raven

Odin has lost a raven. Cross three realms with Huginn, light the beacon and listen for Muninn’s reply. Each of the six optional runes adds to the score. With the [SM83 tools](docs/journal/T01/BUILD.md) on your path, run `cargo xtask lost-raven` and open `target/lost-raven/lost-raven.gbc` in RGB Pocket on macOS or PyBoy on Linux. [Controls, build and verification](examples/lost-raven-rom/README.md)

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

New games open in **RGB Pocket on macOS** and **PyBoy on Linux**. Install the [SM83 compiler and cargo-gb](docs/journal/T01/BUILD.md) and set up your player once.

- **macOS** — Build and run [RGBPocket.app](apps/RGBPocket/README.md) once so macOS can find it. If you have several builds, macOS may choose one from another checkout. To use the Release app built by `cargo xtask pocket`, run `export RGB_POCKET_APP="$PWD/target/rgb-pocket/DerivedData/Build/Products/Release/RGBPocket.app"` from the RGB root. Inspection uses Python 3 and the SM83 LLVM tools.
- **Linux** — Install [PyBoy and set `RGB_EMULATOR_PYTHON`](docs/journal/T01/BUILD.md#prepare-the-rom-packager-and-emulator).

From the RGB checkout with the SM83 tools on your PATH, create and play a standalone copy of Pressure Plate.

```sh
cargo xtask new-game ../my-game
cd ../my-game
./play
```

In Pocket, choose **Game → Copy Session Path** and [attach an MCP observer](pocket/mcp/README.md) so Codex can see the game. PyBoy shares a live PNG with local Codex sessions. Run `./play --pyboy` to choose PyBoy explicitly on macOS. To build just the cartridge, run `cargo gb build`.

Open `src/game.rs` in your new game and move `PLATE` from `(7, 9)` to `(7, 8)`. Close the emulator and run `./play` again. One press of Right now opens the door. For an independent replay of the original and edited game, install the pinned PyBoy on either platform and run `cargo xtask verify-starter` from RGB. [Starter guide](examples/pressure-plate-rom/starter-guide.md)

In a generated game, `./play --inspect` also exposes the player coordinates and door state. Ask Codex whether the door’s appearance matches its internal latch. The starter verification includes the normal and deliberately missed redraw. Declare your own inspectable values in the starter’s `src/inspect_fields.rs`. The key pickup example verifies inventory before pickup and after returning to the starting tile. Run these experiments with `cargo xtask verify-game-state`. [Paired captures](docs/journal/P05/PROGRESS.md)

## Play Pressure Plate

Open a gate by stepping on its switch, then walk through to the other side. Build the standalone Rust game with `cargo xtask pressure-plate` and open `target/p02/pressure-plate.gb` in RGB Pocket on macOS or PyBoy on Linux. Run `cargo xtask verify-pressure-plate` to replay the interaction. [Play and edit the game](examples/pressure-plate-rom/README.md)

## Verify a checkout

Run `cargo xtask verify` at the repository root on Linux x86-64 or an Apple Silicon Mac. Install Rust and Cargo 1.75 or later with rustfmt and Clippy, plus Python 3, jq, curl, tar and shasum. The upstream C reference build also requires GNU Make. Run `cargo xtask --help` to list project tasks. Give the build a writable temporary directory. The dependency-free Rust crate currently builds with `no_std`. V01 adds VM behavior.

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
