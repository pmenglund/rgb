# I02 · Run the optimized VM through Cargo

Started 2026-12-08T16:15:36Z from `c4374cd`. Merge both reviewed fixes through `11a0722` and preserve the Cargo entry point. The working hypothesis is that the build commands should reproduce the V04 ROMs, all 66 gameplay frames and all four workload timings exactly.

- [x] Run the Cargo replay, C benchmark, Rust viability and VM compatibility checks with pinned inputs.
- [x] Verify that the published pilot package and profile still reproduce their original game.
- [x] Record the results and commit locally before starting the next interaction.
