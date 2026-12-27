# P22 · Rust by default

2026-12-26 06:07:54 UTC · Started from 5903b1a after P21. The Rust CLI already has a source packager and installer. Test whether one installation can serve new and existing games without editing a shell profile. Require Foundation, RGB Pocket and Native RGB for automatic merges and release checks. Exercise a clean Mac and Linux source installation, all five starters, an edit, recording, screenshot replay and offline reuse. This work depends on pinned host prerequisites and leaves publication and hardware pending.

06:10 UTC · The source archive and checkout now share a Rust installer. A normal install refuses existing commands. An explicit upgrade checks the versioned link, stages the replacement and switches the command while keeping the previous directory. The default game launcher finds the user installation without PATH changes.

06:13 UTC · Automatic merges used to inspect two workflows. The shared policy now checks Foundation, RGB Pocket and Native RGB, including named jobs for clean Linux and macOS installations. Releases additionally check both workflows that run on the actual merge. RGB Pocket's scripted check runs on the PR.

06:15 UTC · The first clean Apple Silicon run built all five starters. In Beacon Shift we changed the spawn column from 2 to 4 through the local editor, recorded two checkpoints and replayed both in the Rust emulator and PyBoy. The production cartridge hash stayed unchanged.

06:20 UTC · The legacy launcher test expected Python's help text. It now checks the preserved Python entry point. Native tests exercise the Rust launcher and platform selection separately. The full Foundation suite passed with the pinned GBVM reference ROM. A disposable Python install upgraded to a Rust source bundle and then to a checkout build without changing the existing dungeon launcher. The standard source archive now omits the Python CLI, installer, browser servers and cartridge implementation.

06:25 UTC · The Linux run completed the 214-step Beacon Shift route and both checks on the edited world. The clean Mac and Linux installations produced identical SHA-256 results for all five games. The smaller archive repeated the same five results on macOS and passed all 43 native tests on Linux. The Linux SDL test initially loaded a font library from the wheel. Selecting the library exporting SDL_Init fixed the container setup without changing the player or its tests. See [machine-readable evidence](run.json) and [blog notes](BLOG.md).

06:28 UTC · Independent security review found no actionable issues. QA asked for hosted coverage of the Mac player selection and a real legacy package upgrade. Both are now required in Native RGB. Both step bodies passed locally. The source package from `6deae8c` matched the tested archive byte for byte. Local verification took 1220 seconds including implementation and review. Hosted CI is pending a pull request. No release or hardware action was taken.
