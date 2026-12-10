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
explicitly starts Foundation on main through `repository_dispatch`. The
optional paid live diagnosis stays off for these merges. To suspend automatic
merges and review requests, disable **PR policy** in GitHub Actions.

Run `python3 -B .github/scripts/test_owner_merge.py` to test the policy
offline. Run `actionlint .github/workflows/*.yml` to check the workflows.
