# Merging into main

Open a draft to keep a change out of automatic merging. Mark it ready when
it can ship. Foundation and RGB Pocket run on pull requests as before.

- For new PRs opened by @pmenglund from this repository, the PR policy
  checks the latest Foundation and RGB Pocket runs and the individual
  `reference` and `scripted` jobs. Both must pass for the PR head and
  base reported by GitHub. The PR must be clean, open and ready with no
  outstanding review requests. The merge uses a merge commit and pins
  the head SHA. Runs triggered by another account do not qualify.
- Everyone else's ready PRs request review from @pmenglund and stay open
  for manual review and merge, even after approval. A new push requests
  review again if the owner is no longer a requested reviewer.
- PRs opened before the policy workflow was registered remain manual.
  If main moved or a check is stale, update the branch and let CI run
  again. Resolve any conflicts before marking the change ready.
- The policy never checks out a PR head or consumes its artifacts. Its
  merge job uses only trusted main and GitHub metadata. The review job
  can request review but cannot merge.

GitHub Free on a private personal repository cannot enforce branch
protection. Anyone with write access could still merge manually or push
directly. Keep write access limited to the owner. If protection becomes
available, configure a server-side rule before granting others write access.

Merges made with the workflow token do not fire push workflows. The policy
sends the PR number and merge commit in the `rgb-owner-merged` repository
dispatch. Foundation runs on main. [Pocket live diagnosis](../compatibility/rgb-pocket/README.md#live-pressure-plate-diagnosis)
runs on the verified merge commit only when the owner has enabled paid
checks. To suspend automatic merges and review requests, disable **PR policy**
in GitHub Actions.

Run `python3 -B .github/scripts/test_owner_merge.py` and
`python3 -B tools/pocket/test-live-workflow.py` to test the policy and
revision checks offline. Run `actionlint .github/workflows/*.yml` to
check the workflows.

## Recover a missing dispatch

If the merge succeeded but the dispatch failed, the policy log identifies
the merged PR and commit. First check Actions for Foundation and Pocket
runs for that merge. A lost API response can hide a successful dispatch.
Retry a failed run in Actions if it exists. Sending a duplicate event can
start a second paid investigation when the owner has enabled live checks.

Only if the dispatch is missing, sign in as the repository owner.
Save this example as `recovery.json` outside the checkout. Replace
`11` and the example SHA with the PR number and full merge commit from
the log. Confirm both on the merged PR.

<!-- pocket-merge-recovery -->
```json
{
  "event_type": "rgb-owner-merged",
  "client_payload": {
    "number": 11,
    "merge_sha": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
  }
}
```

From the directory containing that file, run
`gh api repos/pmenglund/rgb/dispatches --method POST --input recovery.json`.
This requests the post-merge checks again. It cannot merge a PR or
enable a paid check.

The live workflow accepts this event from the Actions bot or the owner.
Both paths require an owner PR merged by the bot into this repository's
`main` and the same [revision checks](../compatibility/rgb-pocket/README.md#live-pressure-plate-diagnosis).
A rejection leaves the investigation pending. Inspect the GitHub event
actor and the PR's merge actor before considering any change to the checks.
