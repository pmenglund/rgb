# P14 · Edit, play, save and package Ember Vault

[Plan](plan.md) · [Measured run](run.json) · [Blog draft](BLOG.md) · [Map Studio](editor.png)

The four starters share a local room editor. In the dungeon the hero, bat, key and chest have editable positions. Save a room and the existing watcher rebuilds the cartridge. In Chromium we painted a pillar, undid and redid the stroke, moved the hero from cell (9, 9) to (8, 9) and saved. The inspected game reported (64, 72) pixels and cell 21 compiled to tile 7. The HTTP tests also try a wrong token, foreign origin, invalid coordinates, path traversal and a stale revision.

## Playback and persistence

The [PyBoy trace](observation.json) uses P13's original script and reference pictures. The first pickup check failed at frame 473. Unconditional restoration of the hidden score strip added a frame. Restoring the strip only when B is released fixed the original route. The [Pocket replay](pocket.json) compares the production and inspection ROMs across 994 pictures after boot and four map changes. Both streams have the same RGB digest.

[Power-cycle probe](checkpoint.rs) · [Pocket result](checkpoint.json) · [PyBoy test](../../../tools/test_adventure.py)

The DMG adapter writes a pulse to channel two. On Pocket we measured stereo sample peaks of 4800 on pickup and 3360 on save. A fresh machine imported the committed RAM and recovered the same hero position and inventory tile. PyBoy covered key recovery, opening the vault after a cold start, winning, displaying the score, restarting with the record intact and damaging the newer save. In the first resume experiment the bat hit the hero. The bat starts a new patrol after boot. Waiting 12 frames before crossing gave a clear path. Neither test used a player's live save.

## Reproduce

From a checkout with the pinned setup complete, use a fresh destination.

```sh
tools/rgb new --template dungeon --name ember-vault target/ember-vault
(cd target/ember-vault && ../../tools/rgb build && ../../tools/rgb test && ../../tools/rgb load --dry-run)
cargo build --locked --offline --release --manifest-path pocket/Cargo.toml --bin rgb-pocket
python3 -B tools/pocket/test-dungeon.py target/ember-vault pocket/target/release/rgb-pocket
~/.local/share/rgb/sm83/emulator/bin/python -B tools/test_adventure.py target/ember-vault ember-vault
cargo build --offline --locked --release -p rgb-emulator
rustc --edition=2021 -O --extern rgb_emulator=target/release/librgb_emulator.rlib docs/journal/P14/checkpoint.rs -o target/checkpoint
target/checkpoint target/ember-vault/target/cartridge/ember-vault.gb
python3 -B .github/scripts/test_owner_merge.py
python3 -B tools/package-rgb.py --source target/release-check
```

## Distribution and publication

The public workflow accepts an owner dispatch for main, checks the PR and merge, compares two builds, tests installation and defaults to verification only. The publish job has separate write permission. Native bundles remain local. Source releases leave out cargo-gb, compiler binaries, cartridges and the startup header. The logo question remains open for native distribution. See [installation](../../SOURCE_INSTALL.md) and [notices](../../../THIRD_PARTY_NOTICES.md).

The pinned Rust-GB configuration reference is `tools/gb-header-fix/src/lib.rs`, `CartridgeType` and `sram_banks`, at `1f4c0856e13ec4d71f801899e0c64f78cd94e924` (MIT). Only header field values were used. The editor, pulse effects, record layout and artwork use original RGB code and assets. No physical device was accessed and no release was published.

## Independent review and verification

The QA review found that changing a JSON key could exchange the bat and key. The world manifest now binds the names in order. Renaming any of the four objects must fail the build and preserve the compiled positions. The review also prompted two automated checks. [Chrome](../../../tools/test-editor.py) exercises the shipped client in a disposable dungeon, including unsaved changes. [PyBoy](../../../tools/test_adventure.py) drives Select through SDL, terminates and reopens the production player, checks the second save on normal quit, then verifies that malformed and linked battery files stay intact. The initial test driver uppercased a single SDL key, which broke the B shortcut. It now preserves single-letter key names.

The security review found that an overall successful workflow could hide a skipped reference job. [Release verification](../../../.github/scripts/release.py) now requires exactly one completed, successful reference job in the latest post-merge Foundation run. Offline tests reject missing, skipped and renamed jobs and incomplete responses.

Mac and offline Linux runs exercised the four templates. After review the Mac archive ran the full authoring suite again. The Linux follow-up installed the final source release and verified the revised asset compiler and production player using the same two cartridge fixtures. The two hosts produced byte-identical source archives. All 152 regular files were checked for the startup logo and native executable signatures. Local builds and simulated workflow responses cannot establish hosted publication. The final local installation retained the prior command, its player and the original shared tool record. [Usage availability](token-usage.json)

## PR review

On 2026-12-25 at 06:17 UTC, the read-only release check reproduced the tree of [PR #14](https://github.com/pmenglund/rgb/pull/14) at `7685e60`. GitHub returned empty `pull_requests` arrays on both successful CI runs after merge. The initial check rejected that history. When the links are empty, the release check now requires a unique association between the head commit and merged PR and identical head and merge trees. It checks the repository, branch, actor, run times and individual jobs. The live merge policy still requires explicit PR links. All 18 tests in `python3 -B .github/scripts/test_owner_merge.py` passed, including the missing-link and conflicting-history cases. No release was created.
