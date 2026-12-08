# P04 · Read the running emulator screen in Codex

Started from `cb18aaf` at 2026-12-08T21:47:33Z. Local Codex and a game on the same machine can share a project file. PyBoy 2.9.0 provides the pixels and handles the SDL window and keyboard.

- [x] Start a playable window with `./play`, which runs `cargo gb run` in a fresh standalone game. Publish complete game frames at a predictable project-local path and distinguish a running session from a closed one.
- [x] Read the image from another process, use controller input to move within the same game, and compare both frames with the recorded Pressure Plate replay. Open a live frame in Codex.
- [x] Check the existing starter and workspace, review session handling, and commit the results locally. Keep Chromatic and Cloud checks deferred.
