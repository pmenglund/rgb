# P11 · Restore automatic PR handling on a public repository

2026-12-25 03:14:46 UTC. Starting from `9cad544`, restore the automatic merge of a ready owner PR even after both CI checks have finished. Keep the checks tied to the current head and base, keep outside contributions on the manual review path, and never run PR code with the merge token.

All four PR #10 activity runs failed before any job started. The [ready event](https://github.com/pmenglund/rgb/actions/runs/51714264735) reported that GitHub restricts `pull_request_target` by default on public repositories. The existing `workflow_run` path still ran. Use a permissionless PR signal to wake the trusted workflow on the default branch and verify the live PR through the GitHub API. Leave the repository’s public security settings intact.

2026-12-25 03:19 UTC. The signal runs on ordinary pull requests without a checkout or token permissions. The privileged jobs read only default-branch scripts and GitHub metadata. A separate review job finds a fork by its URL-encoded branch, repository ID and commit, even when the run omits PR links. A merge still requires an unambiguous same-repository link, an owner PR and both successful CI jobs for the current head and base.

Security and QA review found no blockers. Added QA's extra checks for a different repository, default branch, missing head branch and draft handling. All 17 policy tests, the live revision tests and actionlint passed. A read-only replay used the two real CI results and restored the associations recorded before #10 merged because GitHub no longer returned links for the closed PR. Simulated merge and dispatch occurred only for the ready PR. Live verification requires the updated policy on main.
