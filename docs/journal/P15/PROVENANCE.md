# Implementation references

The native crate is MIT. Its direct behavioral references are RGB's own files at `d16fd6d07bd575f5722e261aac1fdf39b7da8d37` in [pmenglund/rgb](https://github.com/pmenglund/rgb/tree/d16fd6d07bd575f5722e261aac1fdf39b7da8d37), covered by the root LICENSE. The original files and retained notices remain in place.

| Task | Source paths and symbols | Use |
| --- | --- | --- |
| P15 | tools/chromatic/cli.py parse and development_command, tools/development.py setup and diagnose, tools/managed_tools.py check and check_pocket, tools/prebuilt.py install, unpack and verify, tools/{target-env,check-target-toolchain,build-sm83-toolchain}.sh | Command behavior, lock, receipt and archive checks, bootstrap configuration |
| P16 | tools/game_test.py parse and run, tools/game_inspection.py validate and read_state, tools/frame_png.py write_capture, tools/rom/src/assets.rs pixels | Script limits, memory ABI, opaque PNG and diff behavior |
| P17 | crates/xtask/src/starter.rs create, examples/pressure-plate-rom/starter-play.sh, tools/watch_game.py snapshot and watch, tools/map_editor.py Handler, validate, snapshot and save | Link generator directly, keep browser assets, reimplement launch, polling, local API and constraints |
| P18 | tools/package-rgb.py inputs and publish, tools/install-rgb.py install | Explicit distribution inputs, deterministic headers, staged checksums and versioned destination |
| P19 | crates/rgb-emulator/src/lib.rs Machine, advance.rs advance, tools/rgb_screen.py play | Link existing core, preserve screen sharing and RAM convention |
| P20 | tools/chromatic/{cli,cartridge,usb,picker,inputs}.py execute, Cartridge, backup, session, choose, read_regular | Command gates, storage, session lifecycle and wire protocol |

P20 retains the MIT [chromatic-cli notice](../../../LICENSES/chromatic-cli-MIT.txt) for the indirect protocol reference at [a637538ca326df6c8f9483b46426368e5ad62c02](https://github.com/kingbootoshi/chromatic-cli/tree/a637538ca326df6c8f9483b46426368e5ad62c02). The source paths, protocol sections and transaction symbols are recorded in [THIRD_PARTY_NOTICES](../../../THIRD_PARTY_NOTICES.md#chromatic-usb-cartridge-tooling). No external emulator, compiler or FPGA implementation was translated. PyBoy stays in a separate Python process. The player uses SDL2 as an external system runtime through its public C ABI.

The native Cargo.lock pins registry versions and checksums. Host bundles include the dependency manifests and top-level license and notice files found for Cargo's actual compiler artifacts. The cached number_prefix 0.4.0 package used by cargo-gb declares MIT in its manifest but supplies no separate license file. Review that exception and complete the distribution audit before release. No release or publication was attempted.
