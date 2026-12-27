# DSL06 · Prepare the paired authoring comparison and decide on adoption

**2026-12-27T08:54:26Z** · Fresh unassisted contexts and a held-out recording port can separate gameplay correctness from the effort to author it. Require a real improvement in two task pairs without regression before recommending wider use. [Plan](../../initiatives/rgb-dsl/PLAN.md) · [Run record](run.json)

**2026-12-27T08:55:16Z** · [Trial instructions](TRIALS.md) and the [grader](trials.py) use the [frozen cases](../DSL01/tasks.json). Prepared six fresh projects, stripped the lesson and host oracle, alternated the variants and reproduced the same input manifest twice. During the installation runs I rehearsed the grader on temporary copies. All six unsolved cases failed. The six known-good edits passed host tests and two-emulator checks. Reran the compound-door case from the final journal path. Both malformed exits report Lens object 8, missing target Crowm. Separate changes to a golden image, generated object bytes and SDK source were rejected.

**2026-12-27T08:55:16Z** · **Decision · Keep relay-rules opt-in.** The one-time SDK work is recorded in [DSL02](../DSL02/PROGRESS.md). The new keeper reaction changes one Rust file and has [separate test evidence](../DSL04/PROGRESS.md). Rehearsals by an implementer who knows the solution cannot measure Codex productivity. There are no independent authoring observations yet. Per-run effort, correctness and repair counts remain unknown. Running six independent Codex sessions and opening a draft PR for hosted CI await explicit authorization. No remote changes, integration, cartridge writes or publication.

**2026-12-27T16:36:29Z** · The owner authorized the six independent Codex runs and a draft PR for CI. Resume from `2394fd3` with the frozen tasks and held-out tests. Use fresh, isolated games in the recorded order, with the same installed tools, model and effort. Count repairs and unrelated files independently, record correctness, elapsed time and reported tokens and apply the accepted adoption threshold. Verify draft status and hosted checks on the submitted revision. No merge, publishing, live hardware or paid hardware workflow.

**2026-12-27T16:41:57Z** · Fresh cases matched the frozen input manifest. Started sequential, ephemeral Codex CLI runs with the same default model and effort. Kept each project in its own disposable Git repository without the lesson, host harness, other cases or original checkout. [Draft PR 20](https://github.com/pmenglund/rgb/pull/20) started Foundation, Native RGB and RGB Pocket against the branch. Confirmed that the repository automation excludes drafts from owner merge.

**2026-12-27T16:43:28Z** · The installed command lacks the new launch subcommand. The first pair used the bundled legacy launcher for their own checks. Keep that time in each measurement. The held-out scorer uses the checkout's CLI. Codex also created a project progress record. Preserve the strict score of each original submission. For any newly added PROGRESS.md, evaluate a second private copy without that file to distinguish game behavior from the file-scope check. Keep the original grader unchanged and count every required follow-up.

## Independent authoring trials · 2026-12-27

**2026-12-27T16:54:28Z** · Both link submissions correctly diagnosed the misspelled destination of the Lens exit. Each restored only `Crowm` → `Crown` in the Studio file. Both passed the unchanged scorer. The two chime edits and the rules lift edit passed the host and emulator checks in private copies with only the extra log omitted. All four non-link submissions failed the original file check for adding `PROGRESS.md`. The ordinary Rust lift submission also added relevant assertions to the protected smoke script.

The original Dock door masks already impose both requested conditions. The ordinary Rust submission changed its sound and relied on those masks. After restoring the smoke script in a diagnostic copy, the held-out host check caught entry with power 0 and neutral masks. Separately, for each of 256 power values under each pair of masks, I checked the tile at (17, 9) and the room after pressing A. With the original masks both submissions matched every state. With neutral masks the ordinary Rust edit drew an open door and let the player through incorrectly in 192 states. The rules edit matched every state. The authors' added regression scenarios passed on RGB and PyBoy (38 steps for rules and 44 for ordinary Rust).

**2026-12-27T16:55:46Z** · All five jobs passed on the implementation in [draft PR 20](https://github.com/pmenglund/rgb/pull/20) at `2394fd3` · [Foundation](https://github.com/pmenglund/rgb/actions/runs/52139370197) · [Native RGB](https://github.com/pmenglund/rgb/actions/runs/52139370232) · [RGB Pocket](https://github.com/pmenglund/rgb/actions/runs/52139370125). The three log-only corrections passed the original grader. Their game files and production ROMs matched the diagnostic copies byte for byte.

**2026-12-27T16:58:27Z** · **Keep `relay-rules` opt-in.** All six final submissions passed the original scorer, including the three host tests and the 23-step smoke and 214-step route replays on both emulators. The remaining follow-up corrected the ordinary Rust lift, restored the protected smoke script and removed the extra log. Its expanded 58-step test passed, with zero discrepancies in the separate 512-state check of drawing and activation.

| Starter | Task | First submission | First gameplay check | Follow-ups | Total seconds | Reported tokens |
| --- | --- | --- | --- | ---: | ---: | ---: |
| relay | Lens chime | Fail | Pass | 1 | 179.287 | 1,015,121 |
| relay-rules | Lens chime | Fail | Pass | 1 | 173.370 | 969,243 |
| relay-rules | Dock lift | Fail | Pass | 1 | 261.206 | 1,411,498 |
| relay | Dock lift | Fail | Fail | 1 | 401.587 | 2,383,322 |
| relay | Lens exit | Pass | Pass | 0 | 72.248 | 480,186 |
| relay-rules | Lens exit | Pass | Pass | 0 | 89.359 | 569,419 |

Both starters needed two follow-ups and touched two unrelated files across the three projects, all session logs. The extra source and test files supported rendering, tone inspection or regression checks. Neither starter won a pair by the agreed measures. Counting gameplay fixes alone would favor rules only for the lift. Expansion needs an improvement on at least two pairs with no regression on the third.

[Per-attempt evidence](trials-20261227.json) supersedes the pending observations in [the rehearsal](run.json). There was one run per starter per task. Each attempt used Codex CLI 0.179.0, `gpt-6.3-astra` and `xhigh` effort. Follow-ups started in fresh contexts with the previous files and feedback. Times sum authoring and local verification across attempts, including launcher troubleshooting. Token totals include cached input once. Compare those costs separately from [the one-time SDK work](../DSL02/PROGRESS.md) and [the example lesson](../DSL04/PROGRESS.md). This sample gives no reliable estimate of general productivity.

Only the journal accompanies the trial results. The games were disposable. No participant solution, private session transcript or new binary is included. The PR stays in draft for verification of the journal revision. No merge, hardware run or publication.

### Recheck the Dock lift

**2026-12-27T17:01:15Z** · Independent QA confirmed the scoring and flagged that the supplemental checker was temporary. I saved the [host test patch](door-states.patch) and repeated the check on both initial and both corrected submissions. It reproduced the original 192 tile and 192 transition mismatches on ordinary Rust and zero mismatches on the other three copies. The frozen grader remains unchanged.

From the repository root, set `submission` to a trusted, completed Dock case without the grading harness. Apply the patch only in a disposable copy after the author has submitted their work.

~~~sh
set -eu
root=$PWD
work=$(mktemp -d)
cp -R "${submission:?Set submission to the game directory}" "$work/beacon"
cp -R examples/pressure-plate-rom/templates/relay-rules/host "$work/beacon/host"
(
    cd "$work/beacon"
    patch -p1 -i "$root/docs/journal/DSL06/door-states.patch"
    cargo test --manifest-path host/Cargo.toml --locked --offline -- check_tile_and_transition --nocapture
)
~~~
