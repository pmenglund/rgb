# RGB — Rust Game Boy

RGB aims to make the ModRetro Chromatic a Rust and Cargo game-development target. The pilot compares a Rust port with the GBVM shipped by GB Studio 4.3.3. Follow each active step from the [pilot backlog](PILOT.md). [Intent](INTENT.md) · [Architecture](ARCHITECTURE.md) · [F01 progress](docs/journal/F01/PROGRESS.md)

## GBVM instruction coverage

The extended Rust runtime implements all 134 instructions defined by GB Studio 4.3.3. Emulator tests compare each instruction with the pinned C implementation. The host tests cover 131 instructions, and the target executes the three that call cartridge-supplied SM83 code. [Instruction coverage](docs/journal/V03/coverage.json) · [Validation and reproduction](docs/journal/V03/PROGRESS.md)

## Pilot results

Lantern Room matched the C game across 66 emulator frames. The Rust implementation missed the approved CPU budget in two interpreter workloads and one gameplay frame. All memory budgets passed. Physical Chromatic and Cloud verification are pending. Run `cargo xtask verify-pilot` with the pinned tools to rebuild the local evidence package. [Results and footage](docs/journal/I01/RESULTS.md) · [Compatibility](docs/journal/I01/DASHBOARD.md) · [Time and tokens](docs/journal/I01/EFFORT.md)

## Play Lantern Room

Build the Rust demo with `cargo xtask demo` using the pinned SM83 toolchain. Open `target/p01/rust/lantern-room.gb` in a Game Boy emulator. Move with the directional pad and press A beside the lantern to light it. [Setup and game source](examples/demo-rom/README.md) · [C and Rust replay](docs/journal/P01/PROGRESS.md)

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

Run `cargo xtask verify-oracle` with the pinned emulator to replay the C interpreter and test fault detection. [Build and trace instructions](reference/oracle/README.md)
