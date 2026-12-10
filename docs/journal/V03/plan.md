# V03 · Start a script without clearing game state

Started 2026-12-08 14:46:19 UTC at `f41e308`. The lantern used 59,512 active cycles on frame 38. The B02 profile traced most of that cost to clearing the VM on every launch. A new script should inherit game globals and start with an empty logical stack. Cold reset still clears VM storage.

- [x] Add and test repeated launches, then switch the demo to the new operation.
- [x] Build the instrumented and production games, replay all 66 frames against P01 and rerun the four B01 workloads on the pinned emulator. Retain new identities and timings separately from the pilot. The gameplay limit is 56,179 T-cycles including measurement uncertainty.
- [x] Review the results and commit locally before working on operand fetching in V04.

[Source of the hypothesis](../B02/PROFILE.md) · [Toolchain](../T01/BUILD.md) · [Step log](PROGRESS.md)
