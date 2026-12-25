# Rust player

2026-12-25 06:56 UTC. Connect the shared emulator to SDL2 on Linux, retaining Swift on macOS. Test the player on a dummy SDL backend, including frame capture, input masks and battery boundaries. Report host and operating-system coverage separately.

2026-12-25. SDL2 dummy video and audio on macOS produced a paired frame. A synthetic ROM wrote one completed RAM transaction, producing exactly 8,192 bytes. Inspection left saves untouched. SIGTERM removed the screen file.

The Linux target standard library was not installed on this Mac. Added a Linux hosted workflow and exercised the same Rust player through its hidden command on macOS.

Linux execution and visible window, keyboard and audible playback remain unverified. No Swift changes.

[Run record](run.json) · [Draft and screenshots](../P15/BLOG.md) · [Provenance](../P15/PROVENANCE.md)
