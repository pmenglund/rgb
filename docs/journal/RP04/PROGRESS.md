# RP04 · Match named publications to completed pictures

Started 2026-12-09 04:33:45 UTC on `task/RP04-named-objects` at
`b1f1c5a8fcc0cab202cfb743c29199af126227b9`. Use RP02 LCD timing and
RP03 snapshots with the pinned T01 toolchain. Test whether a generated
fixed-slot publisher can commit the prior game state during the VBlank
before the next picture begins. Require one complete commit, reject stale
and ambiguous values, and reproduce both P05 images at the switch. Stop
R4 and R5 if correct publication cannot fit the window. Preserve the
production identities and PyBoy v1 path.

**04:35 UTC.** The pinned stage-one compiler linked the two 5-byte slots
and selector at 0xc008. The ordinary build retained the P02 hash without
the inspection symbol or path dependency. Separate workspaces produced
the missed-redraw ROM and a relocated starter with a seventh payload byte
for the two-byte `clock.tick` field. The original v1 launcher and P05
tests passed through `cargo xtask verify-starter`.

**04:39 UTC.** All 156 room observations had a complete slot followed by a
single VBlank commit. The named game committed on lines 147–151 and the
extended starter on lines 147–152. At Pocket frame 16, cycle 2,858,392,
the games first published (7, 9) and an open latch. The pictures matched
the [control](../P05/control/on-plate.png) and [missed redraw](../P05/skipped-redraw/on-plate.png)
byte for byte after decoding. Every other pixel matched the P02 route.
After walking through the door the reader retrieved frames 15 and 16
from history and reproduced both in a separate replay with history off.

**04:42 UTC.** Both reviewers identified a recovery issue when one update
is withheld. The writer now selects the inactive slot using the current
selector. The reader forgets an uncertain selector after an invalid interval.
Recovery tests cover missing, partial, late and multiple writes. The bus
tests also drive real overflow and a split echo-RAM store.

The declaration now supplies the writer parameters. The relocated starter
adds a parameter as well as a named field. The verifier checks hashes of
the compiler pins, publisher, generator, example and packaging inputs.
Fresh builds repeated all 156 commits with the same first-open frame.
Run `sh tools/pocket/fixtures.sh` in the target environment, then
`cargo xtask verify-pocket-inspect` in the RP00 host schema environment.
The [run record](20261209T043345Z.json) includes the final trace digests.
