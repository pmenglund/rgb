# P06 · Declare inspectable game values in Rust

Task opened 2026-12-09T21:53:40Z from `85de72b`. P05 supplies the live reader and completed-frame contract. Use the [pinned local SM83 toolchain and PyBoy](../T01/BUILD.md).

## Acceptance and decisions

A fresh, relocated Cargo starter can add a collectible in Rust and answer “Do I have the key?” before and after pickup. A declarative Rust macro can generate both the writer and a resident schema without a parser or extra dependency. Reuse the v1 descriptor consumed by the separate Pocket work. Keep the old example JSON for its historical v1 contract test. Ship only Rust declarations in new games.

## Progress

- [x] Capture selected game values before movement. After display, publish them and resolve the compiled field names from the inspected cartridge.
- [x] Create and move a starter, edit Rust only, run the normal play and inspection commands and check the first pickup frame and subsequent possession.
- [x] Run the starter, P05 redraw and host regressions, obtain independent review, record evidence and commit locally. Cloud and Chromatic remain deferred.

The [step log](PROGRESS.md) holds results and reproducible commands.

## Outcome

The relocated starter exposed the key on the first pickup frame and retained it on return. All local gates passed. See the step log for the review findings and captures.
