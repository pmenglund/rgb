# T02 · Graphics and input on the Rust target

## Local run plan

Started 2026-12-08 03:43:06 UTC from `ea28d62`. The owner approved using the verified local T01 compiler and emulator. Cloud verification stays open under T01. The physical Chromatic test is deferred until the owner has the device.

Build an original Rust cartridge twice and compare the ROM bytes. The hypothesis is that Rust can sample a directional button and update a visible tile during VBlank. Replay a fixed sequence of presses, holds and releases, observe the rendered pixels and verify when the cartridge writes to video memory. Preserve the ROM digest, the replay results and a command to reproduce them. A deliberate fault must be detected.
