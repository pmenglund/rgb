# DSL09 · Repeat the paired authoring comparison

2026-12-28 04:12:29 UTC. Use the [frozen tasks](../DSL01/tasks.json), [order and grading procedure](../DSL06/TRIALS.md) and [adoption threshold](../../initiatives/rgb-dsl/PLAN.md#dsl06--decide-whether-to-expand) on the DSL07 starters with the DSL08 command. One fresh Codex session per attempt, equivalent tools, a separate game per case and the original goal. Hold back the lessons and task-specific expectations. Run the original grader and independently check both the requested Dock behavior and tile over all 512 combinations. Review the link diagnoses manually. Record first attempts and any follow-ups separately. All six final submissions must pass. Wider adoption needs fewer repairs or unrelated edits on two pairs and no regression on either measure. Do not change the default template in this task.

2026-12-28 04:22 UTC. All six initial authors finished. The paired inputs differed only in the two Rust files that implement the rules. Each author encountered an older command earlier on the login shell's path. All found the native tools and completed a route. Five ran the new rule check successfully. Both link authors identified the missing Crowm destination on Lens, confirmed Crown and changed only that one character.

The four chime and lift submissions each included a progress file, which failed the frozen file policy. The unmodified scorer passed on diagnostic copies excluding that file, and both lift implementations passed a separate 512-state check. The extra ordinary Rust game edit keeps the goal lamps consistent with the lift condition. Count it as related. Request one cleanup per rejected submission in fresh sessions. Preserve both the original and the repaired grades. The first evidence collector found two copies of a compiled ROM, so the repeat hashes only the published cartridge.

## Decision · Keep relay-rules opt-in

2026-12-28 04:25 UTC. **Six of six final submissions passed** the unchanged grader, including both smoke and route in both emulators. Each cleanup removed only the log. The compiled cartridge hashes and game file hashes match before and after each cleanup. The table reports first submission time and tokens separately from follow-up time. [Run record](run.json) includes the full per-attempt usage, changed paths, hashes and independent checks.

| Case | Task | Starter | First submission | Seconds | Tokens | Cleanup seconds |
| --- | --- | --- | --- | ---: | ---: | ---: |
| 1 | Lens chime | relay | Extra log | 82.863 | 434,461 | 20.670 |
| 2 | Lens chime | relay-rules | Extra log | 99.137 | 491,677 | 18.506 |
| 3 | Dock lift | relay-rules | Extra log | 89.465 | 437,748 | 16.054 |
| 4 | Dock lift | relay | Extra log | 103.303 | 531,106 | 21.595 |
| 5 | Lens exit | relay | Passed | 49.349 | 257,560 | 0 |
| 6 | Lens exit | relay-rules | Passed | 52.073 | 277,485 | 0 |

Both starters had one strict first-pass success, two unrelated files and two repairs. Neither needed a gameplay repair. The rules lift used one source file and the ordinary lift used two related files. That difference earns no points under the frozen rubric. Neither starter won any of the three pairs on repairs or unrelated files. The threshold requires two wins. The previous [DSL06 comparison](../DSL06/PROGRESS.md) also illustrates why a correct route alone is insufficient. A game can draw and activate consistently with the wrong predicate. The independent Dock check verifies the requested predicate as well.

The model reported input and output token counts, with cached input included once. Summing author sessions including cleanup gives 277.780 seconds and 1,416,920 tokens for ordinary Rust and 275.235 seconds and 1,340,552 tokens for rules. There was one pair per task. Tool discovery, the progress-file convention and concurrent local verification can all affect timings. These observations do not establish a speed advantage. The [one-time SDK work](../DSL02/run.json) took 196 elapsed seconds and is separate from the trial costs.

## Repeat the comparison

Run from the repository root with the pinned tools and PyBoy set up. Authoring uses the logged-in Codex account and consumes usage. Keep the temporary directory private, inspect every submission before executing it and keep review feedback outside the game. The authoring harness isolates working directories and instructions. It does not enforce filesystem read isolation.

~~~sh
d=$(mktemp -d)
tools/rgb install --prefix "$d/kit"
python3.13 -IB docs/journal/DSL06/trials.py prepare "$d/suite"
python3.13 -IB docs/journal/DSL09/score.py "$d/suite" --setup
python3.13 -IB docs/journal/DSL09/authors.py "$d/suite" "$d/initial" "$d/kit/bin/rgb" 1 2 3 4 5 6
~~~

Setup downloads the pinned tools into a fresh grader home next to the suite. Scoring then runs offline with an allowlist of environment variables. After reviewing the edits, run the following command. A nonzero exit preserves a failed score. A diagnostic score without an extra progress file cannot replace that result. Read the link diagnoses separately. Logs are private and created exclusively. To repeat a grade use a new private case directory containing a copy of the submission.

~~~sh
python3.13 -IB docs/journal/DSL09/score.py "$d/suite" "$d"/initial/case-*
~~~

For this run the only feedback requested removal of the unrelated progress record while preserving the existing game edits. Supply one line of feedback on standard input for cases with the same issue. Adapt case numbers to the observed failures. Review the follow-ups before grading them.

~~~sh
python3.13 -IB docs/journal/DSL09/authors.py "$d/suite" "$d/repair" "$d/kit/bin/rgb" 1 2 3 4 --repair-from "$d/initial"
python3.13 -IB docs/journal/DSL09/score.py "$d/suite" "$d"/repair/case-*
~~~

2026-12-28 04:31 UTC. Security review found that the first launchers inherited the parent environment and the scorer relied on its private parent directory to protect logs. The repeatable scripts now allowlist child variables, use a separate grader home and Cargo cache, require private user-owned folders and create owner-only files without overwriting them. Verified the author launcher with a local stand-in and placeholder secrets. Regraded all ten saved attempts with a fresh pinned installation and reproduced every score and ROM hash exactly. No new author responses replaced the original observations. Both QA and security rechecked the changes.
