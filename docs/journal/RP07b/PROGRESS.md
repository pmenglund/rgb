# RP07b · Live Pressure Plate diagnosis

## 2026-12-09 21:07:27 UTC

Baseline `5482aff` on Apple Silicon. The owner added the GitHub Actions
repository secret `OPENAI_API_KEY`. Keep the retry local. No push, remote
settings changes, or paid calls. Can the existing stdio server and replay
checker validate the diagnosis without retaining prompts or raw transcripts?

Exercise the selected Pressure Plate builds with real MCP calls and a local
stand-in for the model. Require a closed-to-open latch transition, a matching
diagnosis of the door pixels, real controls and deterministic replay. Reject
missing or inconsistent evidence. Stop before hosted testing. Live R5 remains
pending until the trusted merged revision runs with Codex on Linux and
replays on both Mac paths using identical fixtures.

## 2026-12-09 · Local verification

The [workflow](../../../.github/workflows/rgb-pocket-live.yml) targets private
pushes to main. A pinned Responses proxy takes the API key on stdin. Only
the model client talks to the proxy. The MCP server starts with an empty
environment and sees one cartridge under the name `plate`.

The [offline run](20261209T210727Z.json) used the real Linux CLI, proxy and
MCP server with a loopback model fixture. It made 42 calls per case.
Both builds opened the latch on frame 16. Only the faulty one kept the
bars visible. The checker rejected a deliberately wrong answer and kept
the two selected observations, images and replay. Both matching Linux
recordings passed headless and graphical Mac replay through frame 16.

QA review prompted a whole-frame comparison against P02, rejection of
extra manifest fields and fallback evidence for setup failures. A changed
pixel outside the door failed even with updated hashes. All five simulated
failure stages retained their status. Actionlint and the existing scripted
evidence regressions passed.

Security review flagged repository-wide access and the shared runner.
The workflow names `rgb-pocket-live`. The owner can restrict this environment
to main and move the key there before rollout. The trusted build stays on
the same disposable runner to keep cartridges out of inter-job artifacts.
No remote settings changed. The key, hosted retention, model access and
live replay remain unverified. See the [reproduction instructions](../../../compatibility/rgb-pocket/README.md#live-pressure-plate-diagnosis).

## Draft PR preparation · 2026-12-09 22:50:24 UTC

Start from Pocket `8ce39b2` and integrate GitHub main `32285d4` in a separate
worktree. Keep the owner's launcher edits separate. The owner authorized
a branch and draft PR for hosted checks. Stop before merge. The owner
moved `OPENAI_API_KEY` into `rgb-pocket-live`. The environment allows only
the main branch and the repository copy was absent at the settings check.
The PR runs Foundation and scripted Pocket. Only a private push to main
can exercise the live credential.

Check whether the extended VM and pilot can keep their existing behavior
and cartridge identities together. The two histories both used V03, so
the [journal](../V03/PROGRESS.md) retains both records. Opcode `0x80` takes
a projectile operand in the extended VM. The pilot rejects it immediately.
Test both read sequences and keep `0xff` as a shared unknown opcode.
Declare the custom SM83 architecture for host lint checks.

The native cartridge exceeded fixed ROM by 117 bytes with the pilot word
reader. Reusing the native byte reader left 65 bytes free. The native
linker build script also changed the Mac pilot ROM even with the native
feature off. Disabling that script in the disposable pilot manifests restored
the approved Lantern Room hash. No expected hashes or thresholds changed.

The Mac color C reference was absent from the approved list. Use the
verified Linux C pair for both parity scripts. All 90 shared programs
matched. The coverage report still shows 131 host and 134 target
instructions. The target pilot passed both scripts and rejected the
dropped-store control. The offline Codex test used a loopback model
fixture and made 42 MCP calls per diagnosis. Both correct diagnoses
replayed through frame 16 in both Mac modes. The wrong diagnosis failed
and retained the selected recording.

QA found that replacing a script cleared extended game state. Script
launch now keeps that state and completes outstanding child handles.
Cold reset clears it. Regression tests cover actors, inputs, scrolling,
scenes, the UI, the loaded flag and a join after replacement. QA also
requested a benchmark rerun. The published timings and fault controls
reproduced, including the existing copy and stack CPU budget misses.

Architecture review found that host builds with native features could
bypass the cartridge word reader. A regression test protects that call.
Only SM83 native builds use the compact decoder. The workspace preparer
copies the whole VM crate and disables Cargo's automatic build script
for the pilot, keeping any additional crate inputs available.

[Local checks and reproduction](20261209T225024Z.json). Local recordings
identify the pre-commit checkout. Hosted checks must identify their own
revision. RP07b still needs a trusted main run and both Mac replays of
that live recording.

## Pause paid runs before merging PR 4

At 2026-12-09 23:13:41 UTC the owner requested a merge with paid checks
paused. Baseline `55f548f` had a private main push trigger and no opt-in.
The job now also requires the Actions repository variable
`RGB_POCKET_LIVE_ENABLED` to be `true`. The variable was absent when
checked. The protected environment and credential remain unchanged.

At 23:14:45 UTC, 64 seconds after starting, actionlint passed all three
workflows. `python3 -B tools/pocket/test-live-workflow.py` passed the
five fallback stages and recording selection. Removing the opt-in from
a disposable copy caused the expected rejection. Live R5 is pending.

## Hosted compiler storage · 2026-12-10 01:00:48 UTC

On `4dd948c`, [Foundation passed](https://github.com/pmenglund/rgb/actions/runs/48428607597).
The [Pocket runner](https://github.com/pmenglund/rgb/actions/runs/48428607715)
ran out of disk space writing the stage-one Rust LLVM archive before
candidate checkout. Both Pocket jobs build that compiler in Docker. Free
the unused Android, .NET and Haskell SDK directories on the disposable
Ubuntu runner before checkout and print disk usage before and after.
The paid job still requires opt-in. Actionlint, shell syntax, step order
and the live fallback test passed locally at 01:01:20 UTC, 32 seconds
after diagnosis. Only the hosted retry can verify the available space.

## 2026-12-10 06:31:25 UTC · Offline acceptance after the MCP error fix

The session source changed at `39b8f21`. To check the new build identity,
ran the pinned Codex CLI with a scripted model and the real MCP server
in an offline Linux container. At frame 16 both builds reported an open
latch and only the faulty build showed bars. The verifier rejected an
incorrect diagnosis. The live acceptance command rejected both offline
recordings. Ordinary replay matched through frame 16 in each Mac player.

The scripted Linux suite passed 691 MCP calls and all 14 compatibility
cases. Both Mac players matched each scripted recording through frame 20.
Six Xcode tests passed. The paid check remains off and live R5 is pending.
[Run record](20261210T063125Z.json) · Finished at 06:35:08 UTC after 223 seconds.

## 2026-12-10 20:39:12 UTC · Cover merges made by the PR policy

Start from `ff3e309` on `task/RP07b-merge-checks`. RP07b requires the
merged revision after each merge to main. The PR policy uses a workflow
token, which suppresses the push trigger. Its dispatch to Foundation
does not yet identify the merge. Check whether the same event can select
the right Pocket revision even if main advances before dispatch.

Require a verified owner merge on private main and the existing opt-in.
Reject forged or unmerged revisions before the protected job. Keep
regular pushes working. Use local event fixtures, read-only metadata,
workflow lint and checkout-free failure reports. Stop before any GitHub
write, credential access or paid invocation. Live acceptance stays pending.

The [policy](../../../.github/PULL_REQUESTS.md) now sends the PR number
and merge SHA in the existing Foundation dispatch. The
[live workflow](../../../.github/workflows/rgb-pocket-live.yml) checks
the repository, actor and merge before requesting the protected
environment. If another merge lands first, the earlier merge must be
an ancestor of the dispatch revision. The verified SHA identifies the
checkout and recording. Both jobs still require the owner to opt in.

GitHub documents the [workflow token trigger rules](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/trigger-a-workflow)
and [dispatch revision](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#repository_dispatch).
Read-only metadata confirmed the ancestry of PR 6 after two newer
merges. All three were manual. No Foundation dispatch was on record.
Verify the dispatch actor and merge actor on the first genuine policy
merge before relying on hosted behavior.

QA found that a lost response could leave the merge without a confirmed
dispatch. Added a tested owner recovery procedure and checked the
90-day failure upload path, condition and missing-file behavior.
Security found no actionable issues. Both reviewers cleared the revision.

On macOS and offline Linux, 10 merge-policy tests passed and all 16
weakened workflow copies failed verification. Actionlint passed. The
pinned offline Codex client made 42 MCP calls per case. It identified
the two frame-16 outcomes and the verifier rejected the wrong answer.
No paid call, credential change, dispatch or push occurred. Live R5 and
both Mac replays of a live recording remain pending.
[Run record](20261210T203912Z.json).

Finished at 20:54:12 UTC after 900 seconds.

## 2026-12-10 22:36:47 UTC · Share the verified compiler with live diagnosis

Start from `8fc7479` on `task/RP07b-live-cache`. Combine the automatic
merge checks from `4c298a2` with the compiler download used in PR 7.
Check that only the verified commit selects the compiler, the read token
stays out of builds and a corrupted archive stops the job. Exercise the
offline diagnoses with the restored compiler. Keep paid execution paused.

The [live workflow](../../../.github/workflows/rgb-pocket-live.yml) now
checks the selected commit before running the same compiler helper as
PR checks. The helper drops the read token before building. An unavailable
archive selects the source build. A bad digest stops preparation and the
pending report identifies the toolchain stage.

On macOS and offline Linux the policy, workflow and compiler tests passed.
All 23 weakened workflow variants failed their checks. The private release
digest matched the pin. The restored compiler reproduced all 10 game files
and 18 diagnostic files. The offline client identified both door images at
frame 16 and the verifier rejected a deliberately wrong answer.

Security and QA found no actionable issues. The main-only environment
restriction is in place and the opt-in variable is absent. The first
automatic dispatch from the updated policy still needs hosted observation.
Live R5 and both Mac replays remain pending.
[Local run record](20261210T223647Z.json) · Finished at 22:47:47 UTC
after 660 seconds.
