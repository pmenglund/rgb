# P04 · Seeing the game from Codex

The goal is to let the author play normally and ask Codex what is on the Game Boy display. Only the game framebuffer is shared. The local image can also be produced by a different emulator in the future. [Plan](plan.md)

A trial with a project-relative Cargo environment setting built the game, then tried to launch SameBoy. The pinned external `cargo-gb` command reads the launching process environment. The starter’s `./play` now sets that value and runs Cargo from the game directory.

In a fresh standalone project on macOS, `./play` opened the pinned PyBoy 2.9.0 SDL window with the original Pressure Plate cartridge. While the player could still use the window, Codex opened its 160×144 PNG and saw the starting player, the switch beside it and the barred doorway. The game publishes at most ten changed frames per second and replaces the PNG atomically. A directory lock identifies the running session. Generated projects teach Codex to check it with `./tools/rgb-emulator --screen`.

The automated run uses the same launcher with SDL's dummy video driver. A separate reader decoded the PNG and matched the existing P02 pixel hashes at the starting square, one step right and on the activated switch. A second launch failed without disturbing the game. Closing the first game removed the live image. Reproduce with `cargo xtask verify-live-screen` and the [pinned tools](../T01/BUILD.md). [Observed hashes](screen-checks.json) · [Published frame after stepping on the plate](open-door.png)

The implementation reads the public PyBoy 2.9.0 `tick` and `screen.ndarray` APIs. PyBoy is a separately installed LGPL-3.0-only host dependency. The PNG writer reuses RGB’s original grayscale encoder and adds RGB output so a color image retains its colors. The existing Pressure Plate and standalone starter replays passed. The host workspace passed on Apple Silicon and in the offline Linux CI container. [PyBoy screen API](https://docs.pyboy.dk/api/screen.html)

QA found the session lifecycle and capture checks sound. The final test also leaves a stale PNG behind and verifies that the reader rejects it. UX review made ./play the first command in the generator and both guides, and added setup instructions for a missing Python executable or PyBoy installation.

Local verification closed at 2026-12-08T21:57:59Z. Elapsed time was 626 seconds. Active time was unavailable. Cloud and physical Chromatic verification are pending. [Usage record](token-usage.json)
