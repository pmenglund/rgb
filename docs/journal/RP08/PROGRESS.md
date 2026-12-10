# RP08 · Compare original Game Boy behavior

Started 2026-12-09 05:42:06 UTC on `task/RP08-dmg-compatibility` at
`293e671e8295ebf64ed920abe347c8ad5c55ba2b`. RP02 provides completed
pictures and RP07a supplies the local verification path. Hosted publication
remains pending. Test whether deterministic inputs and native signals or
logical checkpoints give reproducible comparisons with PyBoy 2.9.0.
Require pinned and reviewed public tests, independent gameplay, paired
Rust diagnostics and an isolated private manifest check. Reject a wrong
reference in a disposable copy. Stop an individual case on uncertain
rights or identity. Keep all private evidence outside the checkout.

**05:57 UTC.** Both emulators reached the four Mooneye success signals
and matched dmg-acid2. Pong moved, paused and resumed. Two clean sets of
paired diagnostics reproduced byte for byte. The initial private test
left the replacement boot screen intact. Initializing the palette made
the synthetic scene deterministic, and an earlier sample caught the
intended mismatch. The local Linux and Mac runs agreed across all ten
cases. The [dashboard](../../../compatibility/rgb-pocket/dmg-results/DASHBOARD.md)
links the individual expectations and observations.

**05:59 UTC.** Security review moved the oracle, expected inputs and
manifest into the reviewed checkout, separate from the candidate build.
Only the candidate probe runs against the reviewed comparison. The Linux
dashboard matched the Mac files byte for byte. The private wrapper now
pipes the path to Python. Use trusted inputs because native PyBoy still
runs on the local machine. QA flagged the window trigger. Pan Docs says
WY matches at the start of a scanline and stays latched on DMG. A new
two-frame test covers the mid-line write and the next frame. A separate
commit will pin this tooling revision in the PR workflow. See the
[run record](20261209T054206Z.json) for limits and commands.

**06:00 UTC.** Pinned the workflow at the reviewed RP08 tools commit
`f2dd49a6f371883ec78e8c83f5ef51c627573dfa`. Actionlint passed. Running
`sh tools/pocket/ci.sh compatibility` from a clean archive of that commit
against the separate candidate reproduced all twelve dashboard files on
offline Linux. No compatibility directory is uploaded. The reviewed
oracle prints the case results in the check log. Hosted CI remains pending.
