# Rust player

2026-12-25 06:56 UTC. Connect the shared emulator to SDL2 on Linux, retaining Swift on macOS. Test the player on a dummy SDL backend, including frame capture, input masks and battery boundaries. Report host and operating-system coverage separately.

2026-12-25. SDL2 dummy video and audio on macOS produced a paired frame. A synthetic ROM wrote one completed RAM transaction, producing exactly 8,192 bytes. Inspection left saves untouched. SIGTERM removed the screen file.

The Linux target standard library was not installed on this Mac. Added a Linux hosted workflow and exercised the same Rust player through its hidden command on macOS.

That run covered macOS only. No Swift changes.

## Local Linux verification

2026-12-25 18:25:22 UTC. Tested commit `3eab65b` in a fresh Linux amd64 Docker container on Apple silicon. The goal was to verify that the Linux bundle can install, discover its compiler, play a game and reproduce the existing game oracles without access to hardware. The inputs were a Git archive of that commit, SDL2, the pinned SM83 prebuilt and the locked Rust and PyBoy dependencies. The container had no host mounts or forwarded devices.

Both the extracted source and the Linux release installed into temporary prefixes. The source archive matched the macOS SHA-256. A second install refused to replace the first. The cold compiler download, offline setup and JSON doctor passed.

The installed Linux player ran Ember Vault using SDL2 dummy video and audio. The PNGs at emulator frames 36 and 42 carried the inspected ROM hash and game updates 4 and 10. SIGTERM removed the live capture and inspection left no save file. The PyBoy fallback also advanced and shut down cleanly. The synthetic player test verified an 8,192-byte save separately.

Every template passed native replay, independent PyBoy replay and comparison. All four inspection ROM hashes matched the [previous run](../P16/replay.json). The deliberate mismatch reproduced both archived PNGs byte for byte. The two Ember Vault builds also matched across 994 post-boot pictures. The archived Lantern Room and Pressure Plate replays passed both positive and negative controls.

See the [Linux run record](linux.json) for commands, scope and hashes. Visible rendering, physical keyboard input, audible output, hosted CI and hardware verification remain pending.

[Run record](run.json) · [Draft and screenshots](../P15/BLOG.md) · [Provenance](../P15/PROVENANCE.md)
