# T01 · Rust boot ROM

Start: 2026-12-08 01:58:16 UTC. Baseline: `e27e96d` on `task/F01-foundation`. F01's verified source and license boundaries apply. Hosted CI and the Chromatic are deferred.

Prove that original Rust code can execute on an emulated Game Boy using an existing, pinned compiler. The ROM must build twice from clean outputs with the same digest, have a valid cartridge header, and reach a marker written by its Rust entry point. Record local host, Linux and actual Codex Cloud evidence separately. Use the emulator to establish that the CPU executed the program.

- [x] Identify the Rust-GB frontend, actual SM83 compiler, its exact LLVM dependency and distributed tools.
- [x] Bootstrap the compiler using available upstream code. Record which environment and source revisions actually build.
- [x] Link an owned minimal ROM and verify its execution under a pinned emulator.
- [x] Repeat the build, preserve measurements and provenance, and verify both correct and faulty cartridge behavior.

- [ ] Run the compiler and boot probe in the RGB Codex Cloud environment. Desktop lists it as ready. The CLI returned no runnable task handle.

[Build commands](BUILD.md) reproduce the local checks. Commit local results before an independent task starts. On December 7, 2026 (Pacific time), the owner approved starting T02 with the verified local Rust toolchain and emulator. T01 Cloud verification stays open. Use a temporary build directory for tools and binaries. If the existing compiler needs substantial new backend work, record that investment decision and continue independent host/oracle tasks. Field values that cannot be measured stay null. Follow the [progress log](PROGRESS.md) and [pilot backlog](../../../PILOT.md).
