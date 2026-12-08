# Third-party sources and notices

RGB's original code uses MIT. F01 uses the components below to establish a reference build. RGB retains the linked MIT license texts in this repository. Each downloaded package keeps its original notices in the temporary build directory. The reference ROM is used locally and discarded.

| Component at the locked revision | Files examined and terms | Pilot use |
|---|---|---|
| GB Studio v4.3.3 | Root `LICENSE` (MIT), `.gitmodules`, `appData/engine/gbvm` gitlink, `src/scripts/fetchDependencies.ts`, `buildTools/dependencies.lock` | Release metadata identifies the inputs. Preserve the [Studio notice](LICENSES/GB-Studio-MIT.txt). The editor, npm dependencies and artwork are outside the reference build. |
| GBVM | Root `LICENSE` (MIT), `include/vm.i`, `include/vm.h`, `src/core/vm.c`, `src/core/core.c`, `src/core/vm_instructions.c` | Inspect these core files for behavior. Preserve the [GBVM notice](LICENSES/GBVM-MIT.txt) and record source symbols and lines for future derived logic. |
| GBVM GBT Player | `include/gbt_player.h` and `third-party/GBT_PLAYER/gbt_player.s` carry Antonio Niño Díaz's MIT notice | Keep the file notices if used. Audio implementation is deferred. |
| GBVM bundled code and fixtures | `third-party/HUGE_TRACKER/`, `lib/*.lib`, `src/core/gb/crash_handler.s`, `test/test1/data/`, and examples include external or generated material. The crash handler credits ISSOtm and Toxa. The hUGE tree includes a sample song and inherited hardware definitions. | Keep these inputs within the upstream reference build. File-level provenance review is required before copying them or distributing the resulting fixture ROM. |
| GBDK 4.5.0 | The release overview identifies distinct terms for the runtime and makefiles (GPLv2 with linking exception), SDCC suite (multiple licenses), lcc driver (custom terms), ZX0 library (BSD-3-Clause), crash handler (zlib), png2asset (MIT), and other utilities. | Use the verified tool package locally or on hosted CI. Preserve its `gbdk/licenses/` directory. Keep GBDK implementation code outside the Rust port. [Release license overview](https://github.com/gbdk-2020/gbdk-2020/blob/5d955df81231a00b8ea23aa3e493f7b6d4aa8091/LICENSE) |

The GBVM source archive and both GBDK packages are pinned by digest. The release tag identifies the published GBDK source tree. F01 has not reproduced the compiler binaries from source. Verify the individual file header, applicable license and retained notice before adding any further source-derived logic. [Reference lock](reference/lock.json) · [Licensing policy](docs/LICENSING.md)

## Rust boot tooling

The boot fixture depends on `gb-rt` and its entry-point macro from the pinned Rust-GB project. Its startup and linker scripts stay in the upstream package. The host-side `cargo-gb` utility packages the ROM. These components offer a choice of zlib, Apache-2.0 or MIT. RGB retains the MIT notice. Cargo records transitive dependencies in the fixture lockfile. [Rust-GB notice](LICENSES/Rust-GB-MIT.txt) · [Toolchain pins](reference/rust-target.json)

Rust-Z80 and its LLVM submodule are external build dependencies. Keep their copyright files, the LLVM exceptions and the compiler runtime licenses with any toolchain distribution. The headless test imports PyBoy (LGPL-3.0-only) on the host. It uses PyBoy's bundled replacement boot ROM. No compiler binary, emulator, or game ROM is included in RGB.
