# Intent

*Draft incorporating the design decisions of 2026-12-07.*

RGB's long-term goal is a fully Rust-centric environment for making games on the ModRetro Chromatic. The first audience is a Rust developer new to Game Boy development. With Rust and Cargo, they should be able to create a project, make a visible change, build, test, and package the game, then play it on their Chromatic before they need detailed knowledge of the hardware.

The feasibility pilot starts with a source-informed Rust port of GB Studio's C-based Game Boy Virtual Machine (GBVM). Its pinned C runtime gives us a reference for how the same game should behave. After the pilot, the first release prioritizes the Rust game-making workflow and preserves the bytecode compatibility demonstrated by the pilot. Running a broader range of existing GB Studio games comes later.

## Runtime pilot success

- Run a small game on the owner's Chromatic Codex Edition. The player can move around a room, interact with an object, and trigger a scripted event. Defer sound, scrolling, multiple scenes, and comprehensive GB Studio integration unless the demo needs them.
- Run the same binary bytecode from a pinned upstream GBVM version on both runtimes. For the pilot features, the Rust runtime must match the C runtime's observable behavior, including the pace of play and the frames on which it responds to input.
- Measure ROM size, RAM and stack use, cycles, and frame time for C and Rust on reproducible scenarios. Use the C baseline to set numerical budgets that preserve gameplay timing and leave enough ROM and RAM for game content. Rust may use more resources than C within those budgets. Report a missed budget as a pilot failure.
- A manual boot is acceptable for the runtime verdict. Assess unattended hardware validation separately by recording which steps run autonomously and which require human intervention. Report host, emulator, Chromatic, and any original Nintendo hardware results separately.

## Toolchain and scope

Target SM83 with a fixed-memory, `no_std` Rust runtime and a portable core that can run on a host for testing. Use existing tools for the pilot and allow small, documented fixes. If a working ROM requires building or substantially maintaining a compiler backend, finish the host-side compatibility work and report the blocker. The owner will decide separately whether to invest in that compiler work.

Keep the project in one monorepo. Develop first on cloud Linux and use the local Mac as the hardware runner. Use existing hardware before considering purchases. The target runtime must operate without dynamic allocation. Prefer pure Rust for the runtime, with small audited assembly shims where measurements justify them. Seek owner approval for material scope changes. Go is suitable for host tooling where appropriate. Replacing the GB Studio editor, writing a Game Boy emulator, and building a general-purpose Rust compiler are outside the pilot.

## Evidence and licensing

Use Codex for all coding and automate review, testing, integration, and reporting as far as practical. Generate a complete compatibility inventory for the pinned GBVM version and a dashboard linking each verified feature to passing evidence on the relevant platform. Preserve decisions, chronology, duration, failures, iterations, measurements, demos, and attribution for blog posts and videos.

RGB's original code uses the [MIT license](LICENSE). Third-party components retain their applicable file-level licenses and notices.
