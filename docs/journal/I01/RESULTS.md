# Lantern Room pilot results

A Rust game built with Cargo booted in a Game Boy emulator, read the controller and executed the lantern script. Against the GBVM runtime shipped in GB Studio 4.3.3, both production cartridges drew the same 66 gameplay frames. The current Rust implementation failed the approved CPU budget. The Chromatic was unavailable for a device run.

| What was tested | Result |
|---|---|
| Rust host compared with C | Nine of 134 pinned bytecodes exercised in 32 generated programs |
| Rust target emulator | Eight bytecodes exercised. Seven appear in paired target traces. The lantern demonstrates two immediate assignments for the eighth. |
| Playability | 66 frames matched in macOS and offline Linux emulation. The instrumented builds also matched on internal state. |
| Performance | Copying eight words and pushing and popping 32 words exceeded the CPU budget. The frame that started the lantern event used 59,512 active T-cycles against a 56,179-cycle limit. All memory budgets passed. |
| Physical and hosted checks | Chromatic runtime, unattended testing, original hardware, Codex Cloud and hosted CI remain pending. |

## Play or edit the game

Open `target/i01/lantern-room.gb`, generated alongside the evidence ZIP, in a DMG-compatible emulator. Press the directional pad to move one tile. Stand beside the lantern and press A. The cartridge reads the controller directly. In the checkout, edit `demo/room.json` and run `cargo xtask demo` to rebuild the Rust game. [Game source and setup](../../../examples/demo-rom/README.md)

## Use the captured footage

The ZIP contains 66 numbered 160 × 144 PNGs from the production Rust cartridge, a lit-room still, and an animated PNG. The preview plays at 12 frames per second so the interaction is visible. The originals contain one still for each emulated display frame. `media/frames.json` gives the exact input and pixel digest for each frame.

- On replay frame 38 the script sets the intermediate lantern state. It first appears on screen in frame 39.
- On frame 39 the script finishes. The final lantern first appears on screen in frame 40.
- On frame 63 the player presses Left into the pillar and stays at (5, 4).

The pair first showed the fully rendered room on boot frame 75 for C and 86 for Rust. Replay frame zero is relative to each game's ready state. [P01 comparison](../P01/PROGRESS.md)

## Verify the results

With the pinned target tools, stable host Rust and emulator available, run `cargo xtask verify-pilot` in the checkout. The command rebuilds the local evidence and writes `target/i01/pilot.zip`. The playable cartridge is a separate local build. Its header contains the Nintendo logo required by the pinned startup. Redistribution rights for that header remain unresolved. The ZIP contains the original gameplay captures, sources and evidence. Its manifest records a SHA-256 checksum for each file. The C fixture ROM and external toolchains are used locally during verification. [Toolchain setup](../T01/BUILD.md) · [Third-party notices](../../../THIRD_PARTY_NOTICES.md)

[Compatibility dashboard](DASHBOARD.md) · [Performance gates](../B02/PROGRESS.md) · [Measured time and tokens by task](EFFORT.md) · [Pilot backlog](../../../PILOT.md)
