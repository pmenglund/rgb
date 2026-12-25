# P12 · Authoring and offline verification

Started 2026-12-25 03:54:34 UTC from `746c077` in an isolated worktree. The acceptance checks cover three editable templates, automatic rebuilds, scripted screenshots and assertions, standalone setup and an offline cartridge preview. The owner deferred physical verification. No cartridge was flashed.

## Approach

The working hypothesis was that the original room and sprite could round-trip through PNG and JSON without changing the pinned production ROM. The Rust host tool validates and quantizes opaque images, packs two bitplanes per row and checks solid map borders before replacing generated data. The original top-down switch, door and dividing wall still come from Rust. Blank and platformer use the same display adapter with different movement rules.

The development watcher owns a single player process. Its test substitutes a long-lived process so the suite can check cleanup and recovery from malformed maps without opening windows. A separate local run used PyBoy with SDL’s dummy video driver to compare frames across a Rust edit. The scenario runner uses an inspection build, starts a fresh PyBoy per script and writes screenshots with the matching inspection record. Tests and previews preserve the production cartridge.

## Reproduce

From a checkout with the pinned development tools and the verification inputs available, run the following commands.

```sh
tools/rgb setup --pyboy
cargo xtask verify
cargo xtask verify-starter verify-live-screen verify-target
cargo xtask verify-rom-tools
python3 -B tools/package-rgb.py target/dist
```

Run the [archive installation](../../../README.md#install-from-a-local-archive) on the matching host. Run `rgb setup --pyboy`, `rgb doctor`, `rgb new --template platformer "Moon Jump"`, then `rgb build`, `rgb test` and `rgb load --dry-run` inside that game. Check `target/tests/smoke/jump.png` and the SHA-256 shown in the preview. See [run evidence](run.json).

## Sources and publication

- Original RGB sources at `746c077`, SPDX MIT. The PNGs encode the existing `examples/pressure-plate-rom/assets/tiles.bin` (player at tile 2). The top-down rows encode `assets/cells.bin`. The additional templates reuse `src/lib.rs` display functions and `src/inspection.rs`. The original production hash remains the oracle.
- The host decoder uses the `png` crate 0.18.1, MIT OR Apache-2.0, pinned by `tools/rom/Cargo.lock`. The separate PyBoy 2.9.0 installation supplies emulator tests.
- The local packager is built directly from Rust-GB `1f4c0856e13ec4d71f801899e0c64f78cd94e924`, `tools/cargo-gb` and `tools/gb-header-fix/src/lib.rs` (header bytes at 0x104–0x133), using the [MIT notice](../../../LICENSES/Rust-GB-MIT.txt). No upstream implementation was translated. Keep binary archives and cartridges local pending logo rights, transitive binary notice review and owner publication approval. No compiler, emulator binaries, ROMs or user games are checked in here.

The Linux PR check runs `tools/pocket/verify-authoring.sh` in the offline host container with read-only dependencies. It builds, installs and tests the Linux bundle. Before any Mac distribution, the owner gate is a clean Apple Silicon installation, including an Xcode build with no existing Pocket app, `rgb doctor --pyboy`, the three-template replay and an archive path and notice review. The local Mac run covers the installer and Xcode portions of that gate.

Security review prompted exclusive archive publication with a checked destination directory. QA review added the Linux installer gate, horizontal movement and landing coverage, and a fail-then-pass check for stale screenshots.

Hardware acceptance and integration CI remain separate gates. Offline tests cannot establish flash, save or physical display behavior.

The installed Mac command and Linux offline container each produced the same three production SHA-256 values. The local container used the Debian Bookworm setup image with read-only Cargo and compiler inputs and a preinstalled PyBoy environment. The exact hosted Pocket image was unavailable locally. Hosted CI is still pending. The prior Mac command was backed up before activation and the game list was compared before switching. The new installer archives and SHA256SUMS are under the local checkout’s ignored target/p12 directory.
