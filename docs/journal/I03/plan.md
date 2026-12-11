# Integrate starter inspection and Pocket follow-ups


Keep Rust-authored game state visible in generated games while Pocket continues to read named objects. Preserve reviewed hardware reports, avoid unnecessary Mac linking and recover the compiler measurements.

## Plan Layout


This plan covers the tested integration. PROGRESS.md and run.json record its outcome. The private cleanup checklist lives alongside the recovery bundle. The final record includes checks, command names and failures. Keep working logs, backups and a post-merge receipt under ignored evidence/I03-20261211T161630Z in the primary checkout. Review the diff before fast-forwarding main and pushing.

## Progress


- [x] 2026-12-11 16:16 UTC. Start from e4af646. Inspect branches, conflicts, stash and worktree contents.
- [x] 2026-12-11 16:23 UTC. Integrated the two inspection formats and recovered the Pocket changes.
- [x] 2026-12-11 16:27 UTC. Rebuilt cartridges, verified both players and reviewed the combined tree.
- [x] 2026-12-11 16:27 UTC. Verified the recovery bundle and copies of ignored files before handoff to the local cleanup checklist.

## Milestones and validation


Merge 8f99093 and 1e238b5. Pick only 356c4f3 from the Mac branch. Restore the two earlier RP07a journal entries from 5ded5ee without its workflow. Merge ece72ca and reconcile starter.rs and game_inspection.py. Ensure the game loop and generated writer still agree on what to publish for the completed picture.

From the repository root, run python3 -B tools/test-inspection-contract.py first. In the pinned SM83 environment described in ../T01/BUILD.md run cargo xtask verify-starter, sh tools/pocket/build-fixtures.sh with a fresh absolute destination and python3 -B tools/pocket/build-diagnostics.py with a new directory. Expect the key to persist at the starting tile. Use the host compiler and these fixtures for cargo xtask verify verify-pocket verify-pocket-compat. Check every named publication, both door appearances and 14 public cases. Run the Mac tests and compare the Rust library timestamp on unchanged rebuilds. Reject any change to the workflow pins or production ROMs.

Before retiring branches, verify the backup bundle with git bundle verify and compare saved files. Recheck each worktree and branch tip. Keep changed work. Verify shared branch tips before deletion and check git status, git worktree list and git ls-remote --heads origin afterward. Restore a branch from its recorded commit in the local bundle if necessary.

## Surprises and Discoveries


The named fixtures replace src/inspection.rs during generation. A clean textual merge of the game loop alone would break that build.

## Decision Log


On December 11 the integration owner chose a single journal because the work crosses starter and Pocket plans. Keep compiled fields for the normal inspection launcher and v2 for Pocket. They have separate callers. Preserve the later merge checks from b5440e9 and the workflow pin at 3f35ea5. Record earlier measurements in chronological order.

## Outcomes and Retrospective


All five game fixtures and all three named descriptors match the original bytes. The relocated starter acquired its key on frame 123. The [run record](run.json) identifies the verified tree and the [journal](PROGRESS.md) describes the review.
