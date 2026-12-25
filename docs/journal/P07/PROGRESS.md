# P07 · Play generated games in RGB Pocket

2026-12-25 00:10 UTC. Make Pocket the default for new macOS starters and preserve PyBoy on Linux and for independent checks. Verify a relocated project, both cartridge modes and launch failures. The existing packager writes a version 1 descriptor that Pocket reads under the game object. Using the registered app lets the project move without storing a checkout path.

00:15 UTC. Launch a new instance by bundle ID or select a specific build with RGB_POCKET_APP. The Mac smoke test opened the inspected game from a directory with spaces. The observer read player (6, 8) and a closed door from the same frame as the screen. macOS picked a registered build from a different worktree, so the README shows how to select a build explicitly.

The generated launcher test exercised both platform choices with a recorded GUI handoff. PyBoy independently replayed both game versions and verified the live screen, missed redraw and key pickup. Freshly built ROMs matched the pinned hashes after older cached images failed the check. Pocket verified all 156 inspection publications.

00:19 UTC. Independent QA found the launcher checks were missing from PR verification. Added a dependency-free check to `cargo xtask verify` and confirmed it caught a missing launcher and reversed defaults in temporary projects. Both verification commands passed again. Hosted CI remains pending. [Run record](run.json)
