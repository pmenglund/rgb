# Third-party sources and notices

RGB's original code uses MIT. F01 uses the components below to establish a reference build. RGB retains the linked MIT license texts in this repository. Each downloaded package keeps its original notices in the temporary build directory. The reference ROM is used locally and discarded.

| Component at the locked revision | Files examined and terms | Pilot use |
|---|---|---|
| GB Studio v4.3.3 | Root `LICENSE` (MIT), `.gitmodules`, `appData/engine/gbvm` gitlink, `src/scripts/fetchDependencies.ts`, `buildTools/dependencies.lock` | Release metadata identifies the inputs. Preserve the [Studio notice](LICENSES/GB-Studio-MIT.txt). The editor, npm dependencies and artwork are outside the reference build. |
| GBVM | Root `LICENSE` (MIT), `include/vm.i`, `include/vm.h`, `src/core/vm.c`, `src/core/core.c`, `src/core/vm_instructions.c` | Inspect these core files for behavior. Preserve the [GBVM notice](LICENSES/GBVM-MIT.txt) and record source symbols and lines for future derived logic. |
| GBVM GBT Player | `include/gbt_player.h` and `third-party/GBT_PLAYER/gbt_player.s` carry Antonio Niño Díaz's MIT notice | The Rust port uses the pinned hUGE configuration. GBT Player is an alternate upstream build option. |
| GBVM bundled code and fixtures | `third-party/HUGE_TRACKER/`, `lib/*.lib`, `src/core/gb/crash_handler.s`, `test/test1/data/`, and examples include external or generated material. The crash handler credits ISSOtm and Toxa. The hUGE tree includes a sample song and inherited hardware definitions. | Keep these inputs within the upstream reference build. File-level provenance review is required before copying them or distributing the resulting fixture ROM. |
| GBDK 4.5.0 | The release overview identifies distinct terms for the runtime and makefiles (GPLv2 with linking exception), SDCC suite (multiple licenses), lcc driver (custom terms), ZX0 library (BSD-3-Clause), crash handler (zlib), png2asset (MIT), and other utilities. | Use the verified tool package locally or on hosted CI. Preserve its `gbdk/licenses/` directory. Keep GBDK implementation code outside the Rust port. [Release license overview](https://github.com/gbdk-2020/gbdk-2020/blob/5d955df81231a00b8ea23aa3e493f7b6d4aa8091/LICENSE) |

The GBVM source archive and both GBDK packages are pinned by digest. The release tag identifies the published GBDK source tree. F01 has not reproduced the compiler binaries from source. Verify the individual file header, applicable license and retained notice before adding any further source-derived logic. [Reference lock](reference/lock.json) · [Licensing policy](docs/LICENSING.md)

## Rust boot tooling

The boot fixture depends on `gb-rt` and its entry-point macro from the pinned Rust-GB project. Its startup and linker scripts stay in the upstream package. The host-side `cargo-gb` utility packages the ROM. These components offer a choice of zlib, Apache-2.0 or MIT. RGB retains the MIT notice. Cargo records transitive dependencies in the fixture lockfile. [Rust-GB notice](LICENSES/Rust-GB-MIT.txt) · [Toolchain pins](reference/rust-target.json)

Rust-Z80 and its LLVM submodule are external build dependencies. Keep their copyright files, the LLVM exceptions and the compiler runtime licenses with any toolchain distribution. The headless tests and the playable screen adapter import the separately installed PyBoy (LGPL-3.0-only) on the host. It uses PyBoy's bundled replacement boot ROM. I01 builds the production Rust ROM for local play outside the evidence ZIP. The pinned Rust-GB startup includes the 48-byte Nintendo logo in the cartridge header at offsets 0x104–0x133. RGB has not established redistribution rights for that logo. Its linked SM83 memory routines come from `compiler-rt/lib/builtins/sm83` at LLVM commit `3363179afe9a06272d1da3036476767a0232f4ba`. The Rust core comes from the pinned Rust-Z80 compiler. RGB retains their license texts alongside the Rust-GB and GBVM notices. [SM83 builtins](LICENSES/SM83-builtins.txt) · [Rust MIT notice](LICENSES/Rust-MIT.txt)

## Pocket compatibility cases

Use the [reviewed revisions and symbols](docs/journal/RP08/sources.json)
only for the internal comparisons. Retain the MIT notices for the
[Mooneye Test Suite](LICENSES/Mooneye-MIT.txt),
[dmg-acid2 and mgblib](LICENSES/acid2-MIT.txt),
[GB Pong, including its inline graphics](LICENSES/gb-pong-MIT.txt) and
[RGBDS tools](LICENSES/RGBDS-MIT.txt). Pan Docs and the hardware.inc
register definitions are CC0-1.0. The public fixtures and reference pixels
stay outside Git and uploads. The startup logo restriction above still applies.

The [CGB cases](docs/journal/RP09/sources.json) use
[cgb-acid2 and mgblib](LICENSES/acid2-MIT.txt) and
[GBC Conway](LICENSES/gbc-conway-MIT.txt) under MIT. The latter's patterns,
glyphs, palette and music are in its C sources. The build uses the pinned
GBDK Linux package with its upstream license directory intact. No GIF,
ROM, toolchain archive, music or third-party screenshot is published.

The V03 Rust instruction handlers and native calling convention use the pinned MIT-licensed GBVM core, headers and encoders. The emulator fixture extracts one compiled routine at test time from the locally built C cartridge. [Derived symbols and provenance](docs/journal/V03/PROGRESS.md) · [GBVM MIT notice](LICENSES/GBVM-MIT.txt)

## Rust hUGETracker playback

GBVM bundles SuperDisk's hUGEDriver. The Rust player follows the song format, effects and channel behavior in `third-party/HUGE_TRACKER/hUGEDriver.asm`. The frequency table in `crates/rgb-vm/src/tracker.rs` comes from `include/hUGE_note_table.inc`, written by SuperDisk in 2019. Both bundled files match upstream Git blobs (`6a484599d3c1f3df1cd7a6e63adec4a321780004` and `62e03e0884426697f5faedce05f29c726fb12124`, respectively). Upstream states, “hUGETracker and hUGEDriver are dedicated to the public domain.” The provenance identifier for this dedication is `LicenseRef-hUGEDriver-Public-Domain`. [Upstream dedication](https://github.com/SuperDisk/hUGEDriver/blob/d6863d29472e1e2fa75e75c3c826cda7e70b0c8e/README.md#license)

## Chromatic USB cartridge tooling

[kingbootoshi/chromatic-cli at a637538](https://github.com/kingbootoshi/chromatic-cli/tree/a637538ca326df6c8f9483b46426368e5ad62c02) is MIT licensed, copyright 2026 kingbootoshi. [Retained license](LICENSES/chromatic-cli-MIT.txt). The host tools in `tools/chromatic` use its `PROTOCOL.md` (Session, Packets, Save memory, ROM banks, Flash chip) and `src/chromatic_cli/cli.py` (cart_session, transact, read_fram, select_bank, check_flash_chip, erase_sector, program_bank and cmd_write_rom) as references for bus transactions, erase polling, verification and FPGA session lifecycle. RGB adds its own transport, backup and restore workflow, checks and emulator tests. The operator supplies ModRetro's image locally. The external openFPGALoader program is installed separately. Neither is bundled.
