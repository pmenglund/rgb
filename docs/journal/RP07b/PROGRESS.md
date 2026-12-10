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
