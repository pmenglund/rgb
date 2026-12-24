# D04 · Chromatic cartridge tools

2026-12-24 20:12:08 UTC. Make the Codex cartridge accessible from Cargo for inspection, ROM and save backup, verification, homebrew flashing and save restoration. Test the protocol against an independent simulated MBC5 cartridge with injected faults. Keep live writes explicit and separate from CI. The D03 USB investigation suggests macOS can use a temporary Cart Clinic image, openFPGALoader and the system serial interface without adding Rust dependencies.

**Local verification.** The new Cargo entry point previews the 512 KiB Arcade image and 4 MiB diagnostic offline. A simulated full-capacity cartridge accepted Arcade across eight sectors. The code compared the complete output and verified that all 32 KiB of saves survived. An additional macOS pseudo-terminal loopback exercised the real serial configuration and echo path. The simulated bus cannot establish the timing or response format of the physical FPGA.

Homebrew installed openFPGALoader 1.2.0 with GWU2X support. The user-supplied Cart Clinic image matched the local fingerprint. Player 01 was absent when the passive checks ran. No live session or flash was attempted. Local reference verification used pinned, hash-checked archives. Hosted CI and physical compatibility are pending.

**Independent review.** QA flagged window-relative serial replies. Both the complete bus address and the exact expected window offset are now accepted. Security identified the possibility that polling only the first erased byte could miss an unchanged sector. All 64 KiB are now checked before programming. Both reviews flagged erase timeout handling. A polling failure or timeout now requests read-array mode and reports recovery status. Regression tests cover these cases. The full-size simulation also passed with relative replies.

[Run evidence](run.json) · [Usage](../../../tools/chromatic/README.md)
