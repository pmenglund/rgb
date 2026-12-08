# Reproduce the B02 comparison

Prepare the pinned compiler and PyBoy environment in [T01](../T01/BUILD.md). Run `cargo xtask verify-benchmark verify-viability` from the repository root. The first task rebuilds and repeats the four C workloads. The second measures Rust on the same bytecode, replays both production games and prints peak T-cycles side by side. Set `RGB_ARCHIVE_DIR` to verified local archives for an offline C build. The current verdict is written to `target/b02/report.json`.

To reproduce the original launch cost with the same toolchain, run `RGB_PILOT_FULL_RESET=1 RGB_EVIDENCE_DIR=target/b02-pilot cargo xtask verify-viability`. The pilot and profile reproduction commands select that build automatically. [Original verdict](report.json) · [Current launch measurements](script-launch.json)

## Four interpreter workloads

The Rust test cartridge links the exact byte strings from the [C baseline](../B01/macos.json). PyBoy sends physical button events and records the return values and global 7. The clock counts CPU T-cycles from entry to return of a non-inlined wrapper around one scheduler pass, including Rust's conversion of its result. The verifier checks the compiled interrupt mask and call/return sequence. Eight NOPs must take 32 T-cycles. Workload totals sum all passes in the same logical frame. Unmarked and complementary stack-marker runs must agree. Neither interpreter emits an instruction trace during timing.

## Production replay

The tester verifies each production ROM against its recorded digest and checks that the replay-state symbol is absent. Both launch modes use the same P01 expectations for the full map, rendered pixels, controller sequence and one VBlank IRQ per measured frame. Timing starts after the room is ready. The replay records the boot frame separately.

Each validated idle loop reads the LCD line register, compares it to 144, then executes a conditional branch. A callback at that branch credits the preceding load and comparison plus the taken or untaken branch cost, 32 or 28 T-cycles in total. All other cycles, including IRQ entry, service, game logic and drawing, count as active. The gate adds 64 cycles to each observation because either edge of a display interval can split a 32-cycle iteration. Polling the previous and next instructions separately could stall the pinned emulator when adjacent breakpoints were active. The branch-only measurement reproduced on both emulator hosts. The frame array index matches the P01 replay index.

The Rust link uses only the fixed window. The reported occupancy reserves every byte up through its last linked section, including the header and gaps. The rest of the image must contain the packager's padding. The C bank totals come from GBDK's link report. Rust has static storage for the VM and no allocator. For C the static end includes absolute allocations and the map must show an empty heap. The memory gate measures the gap from the static end to the stack pointer in startup code. After the room is ready, two independent runs fill unused RAM below the current SP with complementary markers. Both must observe the same deepest overwritten byte and match the timing and visuals of the unmarked run. This measures stack writes exercised by the replay.
