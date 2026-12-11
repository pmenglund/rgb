# RP07a · Run the scripted player offline

Started 2026-12-09 05:21:29 UTC at `079eb12adc78016137255f1f123299c8d3159856`
on `task/RP07a-offline-verification`. The RP05 Linux protocol and RP06
Mac replay must agree on one sanitized timeline. Test whether a cold
provisioning job can prepare inputs for a network-disabled, read-only
checkout. Require explicit failures for missing fixtures, gameplay, replay
and authorization regressions. Check retained evidence for secrets, raw ROM
bytes and memory. Stop publication if access or retention cannot be verified.
The owner's live authentication decision remains deferred.

**05:30 UTC.** The first Linux run stopped during executable selection.
Debian jq 1.6 returned status 4 for a final Cargo event with no match.
Selecting from the full event array worked on macOS and Linux. From an
empty registry cache, the pinned host image fetched locked dependencies
and then passed the offline suite on a read-only checkout. A separate
fresh Mac target build reproduced all five cartridge roles byte for byte.
Linux used those same Mac-built fixtures. The cold Linux compiler bootstrap
and hosted pull request remain unverified.

**05:34 UTC.** The isolated runner selected 86 files and checked them
again after the writer exited. Both Mac replay modes verified all 20
frames of each Linux recording. The opening at frame 16 matched the latch
in both builds, with bars visible only in the missed redraw. Disposable
changes to memory, gameplay, observer outcomes, the file list and retention
failed their intended checks. A withheld faulty cartridge produced an
explicit input failure and a 30-day manifest. The repository reported
private visibility and a 90-day retention limit. No artifact was uploaded.

**05:40 UTC.** QA replaced a PNG and updated its file hash. The verifier
now decodes the RGB rows and checks them against the sibling observation.
A disposable frame swap with an updated manifest fails this check. Security
review prompted separate preparation and candidate checkouts. The workflow
pins [the reviewed scripts](../../../tools/pocket/ci.sh) at
`6822f2812b5424d8363720fb7d1fb32a958e24bc`. The networked containers see
only the compiler setup, manifests, locks and empty Cargo targets. The
offline verifier reads the finished recording from a read-only mount.

Both images rebuilt with checked package inventories and Rust component
digests. The Linux cargo-gb install and offline resolution of both target
lockfiles passed. The packager runs as a Cargo subcommand with its bin
directory on PATH and only accepts build, run and clean. An exploratory
help probe was unsupported. No cache is shared across workflow runs.

**05:41 UTC.** The pinned tooling checkout and separate candidate passed
the Linux verification and upload checks locally. The final Mac and Linux
runs each exercised 519 MCP calls. Compared every observation, excluding
volatile handles, and both input logs. Both console and headless replays
passed through frame 20 for each role. The [record](20261209T052129Z.json)
lists hashes, commands and limits. The workflow passed actionlint. The
hosted PR and the cold Linux compiler remain pending. RP07b stays deferred.

## 2026-12-09 14:15:19 UTC · Retry the cold build and replay

Started at `6b154d48fb78e8d0ff342e6d7bb75fb02bb23458` on a clean RP10
tree. Use `task/RP07a-retry` for the retry. Test whether the pinned
preparation can provision the Linux target compiler in a fresh directory.
Require offline game and MCP checks, regression rejection, both retention
paths and both Mac replay modes. Keep hosted PR evidence separate. Stop
on unverifiable inputs or resource exhaustion. The local Docker VM has
four CPUs, 2,066,329,600 bytes of RAM and 1 GiB of swap. Xcode first-launch
setup now reports success.

**14:19 UTC.** The owner selected a local retry. No branch or artifact
will be uploaded. Fresh target builds on Mac reproduced all five fixture
roles and six diagnostic pairs. The offline Mac suite passed 519 calls
across 14 tools. The console verified 66 Lantern pictures, all eight
keys, release and handoff behavior. Xcode 27.2 passed all three scheme
tests. It reported a thread priority warning in the handoff test.
An independent Linux run with the faulty ROM withheld stopped at input
validation and produced a verified failure manifest with 30-day retention.

**14:26 UTC.** Linux verified 518 calls across all 14 tools and 86
selected files for 14 days. Both Mac modes replayed each Linux recording
through frame 20. Compared the two input logs and all 40 observations
across hosts, excluding volatile session, run and capture handles. They
matched, along with the gameplay, inspection and 14 public case reports.
Linux used the new Mac-built cartridges for these checks.

The first cold preparation stopped at the compiler clean-tree guard on
the Mac bind mount. Both hosts subsequently reported clean individual
trees, so the original cause is uncertain. Reconstructed the pinned
compiler and submodules from their Git objects on a separate Linux volume.
The unmodified guard passed there. Stage-zero downloads began.

**15:23 UTC.** Four parallel jobs lost the compiler process on
`InstrRefBasedImpl.cpp`. With two jobs that file built, then Linux
killed the compiler on `SLPVectorizer.cpp`. The container recorded
`oom_kill 1`. Retrying with a single job on the same new Linux volume,
without changing the shared VM limits, source or acceptance checks.

**15:42 UTC.** The single-job build passed the vectorizer. Docker exited
with status 137 after 349 more steps and its socket disappeared. When it
returned, the same local Docker context reported eight CPUs and
16,746,086,400 bytes of RAM. Verified both source revisions and the Ninja
log on the surviving Linux volume. Continued the same build with eight
jobs. No shared Docker settings were changed by the agent.

**16:28 UTC.** The pinned compiler built on Linux from the fresh source
and object directories after resuming the interrupted work. The final
invocation reported 44 minutes 41 seconds of wall time. The
toolchain reported Rust 1.101.0-nightly at `09f857042` and LLVM 23.1.5.
Two source links could not be dereferenced when copying the stage-one
compiler out of the volume. Verified every regular file against the
volume and all five compiler and linker digests before starting the
offline build. The target fetch succeeded on retry after a temporary DNS
failure. Both lockfiles also resolved with networking disabled in Cargo.

**16:35 UTC.** The Linux-built fixtures, descriptors and all six pairs
of diagnostic cartridges matched the new Mac builds byte for byte.
The final network-disabled Linux run used the Linux builds. It passed
518 calls across 14 tools, 156 publications, 66 Lantern frames and 20
Pressure Plate checkpoints. All 14 compatibility cases matched the
checked-in reports. Withholding the faulty cartridge failed explicitly.
The verifier confirmed the 14-day and 30-day manifest policies.

Mac replayed both Linux recordings through picture 20 in the headless
runner and in the console. Both input sequences and all 40 observations
matched after removing volatile handles. The [retry record](20261209T141519Z.json)
identifies the builds, failures and results. To reproduce, follow the
[offline steps](../../../compatibility/rgb-pocket/README.md#scripted-pr-check-and-replay)
on a Linux filesystem, running `sh tools/pocket/ci.sh compatibility "$work"`
after verification. Use the same revision on Mac. The local target build
started cold and needed recovery. An uninterrupted hosted check and actual
Actions retention remain unverified. No push, PR or upload.

## 2026-12-09 16:40:06 UTC · Uninterrupted preparation

Started from `52ec1307ec1a8a7fa49cd0081062b519891d0a8c` on
`task/RP07a-retry`. The last local check rebuilt Linux cartridges but
required manual staging. Test whether an empty Linux-native build volume
and automatic export of the compiler files let one prepare command
finish without recovery on the eight-CPU local VM. Keep the reviewed
inputs separate from the candidate. Require matching ROMs, offline
verification, failure controls and both Mac replay modes. Stop on
identity or isolation failures. Keep the owner's local-only scope.

**16:45 UTC.** The previous compiler passed a disposable export check.
All five digests matched and the staged compiler ran without source
links. The workflow also selected 14 days after a successful scripted
run even if the public comparison failed. Exercise that path with a
withheld public input. Require a verified 30-day bundle while preserving
the complete scripted recording. Reject incomplete success evidence.

**16:49 UTC.** Withholding the faulty cartridge stopped verification at
inputs. Withholding Pong from a separate copy of the previous Linux
run failed only that public case. The reviewed verifier retained the
86 checked files with a 30-day failure manifest. A nested test mount
failed because its parent was read-only. Mounting the complete tools
directory read-only allowed a byte-identical Lantern build.

**17:21 UTC.** The first bootstrap finished in 35 minutes 17 seconds
and the exported compiler passed its checks. The outer shell exited 2
with an unmatched quote after the command. I had replaced its script
while it was running. Both versions parse independently. Started another
empty preparation from a fixed copy with before and after hashes.

**17:37 UTC.** The first exported compiler built matching game fixtures
and all six diagnostic pairs. The offline checks passed on Linux (519
MCP calls) and Mac (516 calls). All 14 compatibility reports matched.
The two Linux recordings matched 40 Mac observations and passed both
replay modes. These runs used the baseline plus the working CI changes.

**18:01 UTC.** The fixed copy completed preparation in one invocation
from 17:21:40 to 18:01:01 UTC. The compiler build took 34 minutes 39
seconds. The before and after hashes matched for the wrapper, Dockerfile
and target script. Both exports had identical tool manifests. Docker
image layers were available locally. The compiler checkout, volume,
dependency directories and game inputs were fresh. Removed an extra
newline in the checksum input and verified all five entries without the
format warning.

**18:05 UTC.** Security and QA review found that the export omitted
copy checks for two LLVM tools. Security also requested a fresh staging
directory and rejection of links and extra files. The new exporter
verified all 88 files on a previous Linux build. Disposable mutations of
both LLVM tools, a link and an extra file failed validation. Began a
new preparation at 18:04:17 with the revised export in a fixed snapshot.

QA found that the compatibility failure manifest lacked case details.
The reviewed verifier now checks each report digest and its dashboard
verdict, then saves only the public case ID, fixed verdicts and digest.
The withheld Pong case retained `missing_input` and 30 days. The
positive path kept all 14 cases and 14 days. Extra fields were rejected.

**18:37 UTC.** The revised cold preparation finished at 18:37:49 UTC
in 33 minutes 32 seconds. The compiler itself took 29 minutes 28 seconds.
Every one of the 88 exported files matched the previous cold build by
relative path and SHA-256. No symlinks remained.

**18:39 UTC.** The first Mac rerun reused an xtask executable that
resolved its scripts against a previous checkout. Discarded that run
as evidence for the new tests. A fresh Cargo target passed with the
export mutation checks in the log, 518 calls across 14 tools and all
compatibility rejection tests. Both reviewers checked the changes
again and reported no remaining substantive findings.

**18:51 UTC.** Pinned the workflow to `0b05373`. Checked the cold
preparation inputs against that commit and used separate archives of
it for the reviewed runner and the candidate. Fresh offline builds
matched every Mac fixture and diagnostic. Linux passed 516 MCP calls
and Mac passed 519 across the same 14 tools. All 156 publications,
14 compatibility cases and 40 cross-host observations matched. Both
Mac modes replayed both Linux recordings through frame 20.

Withholding the faulty ROM stopped the committed revision at input
validation. Withholding Pong kept 86 verified files and the blocked
case. Both failure manifests requested 30 days and the successful
manifest requested 14. The [run record](20261209T164006Z.json) includes
the hashes and the private local evidence directory. Follow the
[Docker and replay steps](../../../compatibility/rgb-pocket/README.md#scripted-pr-check-and-replay)
to reproduce. The local retry passed. The hosted PR and actual storage
retention remain unverified under the owner's local-only instruction.

## Check the recording before Mac replay

Started 2026-12-09 20:34:55 UTC on `task/RP07a-replay-origin` from
`6bb9bc00751ec4d7c108eccb79295b6943fa7bd7`. During a clean local rerun
the documented generic verification accepted a prior Mac recording and
a prior Linux recording without an expected revision. Both were valid
recordings. Neither was the Linux result for the current checkout.
Require the Mac PR replay procedure to check the checkout revision,
Linux platform, selected compatibility results and both local fixture
identities before starting playback. Stop on any mismatch. Keep standalone
replay available for personal recordings. No hosted runs or uploads.

Finished 2026-12-09 20:39:15 UTC after 260 seconds. The clean source
run at `6bb9bc0` used the pinned tools and previously prepared inputs.
Mac and offline Linux each exercised 680 calls across 14 MCP tools.
All 14 compatibility reports, 40 observations and nine additional
crossing checkpoints agreed. Both Mac modes reached frame 53. Withholding
the faulty cartridge stopped input validation and requested 30 days of
retention. The successful run selected 86 files for 14 days.

The [PR replay command](../../../tools/pocket/replay_pr.py) then rejected
the real earlier Linux recording and the current Mac recording. It played
both matching Linux recordings through frame 20 in both modes. QA asked
for independent mutations of both ROMs and descriptors and proof that
no player starts on any rejection. Both hosts passed the expanded checks.
See the [run record](20261209T203455Z.json) for hashes and commands.
A manifest cannot authenticate its source. Hosted execution and storage
remain unverified. The Mac was locked during the separate manual window
check, so physical dragging and the system file picker remain unverified.

## Hosted PR replay · 2026-12-10 05:45:20 UTC

[PR 4](https://github.com/pmenglund/rgb/pull/4) passed
[scripted Linux verification](https://github.com/pmenglund/rgb/actions/runs/48444883237).
The tested tree at `c4a2baa` matches merged main at `61d19f9`. The private
archive matched GitHub's SHA-256 and 14-day expiry. At the exact tested
revision, `python3 -B tools/pocket/replay_pr.py BUNDLE` verified 86 files,
14 compatibility cases and the Mac fixture identities. Both recordings
matched through frame 20 in the headless player and graphical console.

[Run record](20261210T054520Z.json) · Finished at 05:47:58 UTC after 158
seconds. The earlier hosted failure preceded artifact collection. Only
local tests verified the 30-day failure policy. Select any milestones for
durable private storage before the successful artifact expires on December
24 at 03:46 UTC. The paid investigation remains paused.

## 2026-12-10 06:11:29 UTC · Reconcile rollout evidence

At `2153cbf` the accepted plan still listed RP00 as the next step.
Checked its source hashes and linked the task results without changing
the acceptance criteria. The only failed Pocket run, `48428607715`,
had zero artifacts. The successful ZIP matched all 86 files and the
manifest. A temporary private copy and its Mac replay record passed the
checksum check. Durable storage is still pending.

[Run record](20261210T061129Z.json) · Finished at 06:16:41 UTC after 312 seconds.

## 2026-12-10 06:17:41 UTC · Keep a record when no PR recording uploads

At `7a3f844` a compiler failure could leave no artifact, as happened in
[run 48428607715](https://github.com/pmenglund/rgb/actions/runs/48428607715).
The private PR workflow now tries to save a fresh 30-day manifest of the
revision and step outcomes when a failed job has no uploaded recording.
It reads no checkout files. A verified recording still takes precedence.

Security review found no issues. QA identified a gap when verification
passed but the upload failed. The fallback now checks the upload outcome.
The Mac and offline Linux suites exercised all nine stages and passed
682 and 680 MCP calls respectively across 14 tools. Five workflow mutations
were rejected. With fixtures withheld, Linux selected the expected 30-day
failure manifest. Actual hosted expiry still requires a failed run with
a successful upload. An exhausted runner or unavailable artifact service
can prevent the fallback itself from completing.

[Run record](20261210T061741Z.json) · Finished at 06:23:55 UTC after 374 seconds.

## 2026-12-10 17:37:05 UTC · Archive the PR 4 milestone

At `bf1de3f` the owner selected `~/src/pmenglund/rgb/evidence` on the
Mac. Verified that the root `/evidence/` ignore rule excludes the entire
archive before copying the recording, Mac replay record and checksums to
`~/src/pmenglund/rgb/evidence/rgb-pocket/pr-4`. The directories use mode
0700 and the files use 0600. The ZIP matched GitHub’s SHA-256. Extracting
it again verified the manifest, all 86 files and 14 compatibility cases.
Retain this copy indefinitely. Backup coverage is unknown.

The owner chose normal PR checks. Check actual 30-day retention on the
next genuine failure that produces an artifact.
[Archive record](20261210T173705Z.json) · Finished at 17:38:58 UTC after 113 seconds.

## 2026-12-10 19:25:09 UTC · Reuse the Linux compiler across Pocket checks

Baseline `96ce90d`. In [PR 4](https://github.com/pmenglund/rgb/actions/runs/48444883237)
preparation took 9,354 of 9,867 seconds. Test whether the verified Linux
x86-64 export can remove the compiler build while keeping dependency
preparation and every offline check. Compare the two cold exports and
the rebuilt games. Reject changed bytes, stale pins and unexpected files
before use. Keep a cold path and leave PR 5 and paid checks unchanged.
Stop on a provenance mismatch or if any fixture or comparison differs.

Prepared the compiler from two matching cold exports. All 88 files and
modes matched. The archive contains only those files and 22 upstream
notice files. The two packaging runs produced the same SHA-256. The
reviewed setup at `3f35ea5` verifies the archive before extracting it
and keeps the compiler out of the networked dependency build.

With existing Docker layers and the archive on disk, preparation fell
from 33 minutes 32 seconds to 62.91 seconds. Restore took 1.96 seconds.
All 10 game fixture files matched the current Mac build. Only the source
hashes in an older inspection manifest differed. All 18 diagnostic files
matched the cold build. The Linux suite passed 692 calls across 14 MCP
tools and 14 compatibility cases. Both Mac players replayed both games
through frame 20.

Security found no actionable issues. QA recommended a packaging test.
Added a synthetic round trip and rejected mismatched exports on Mac and
Linux. The archive remains private on this Mac. Hosted performance is
unmeasured. See the [run record](20261210T192509Z.json) and
[reproduction steps](../../../compatibility/rgb-pocket/README.md#scripted-pr-check-and-replay).

Finished at 19:46:09 UTC after 1260 seconds.

## 2026-12-10 20:08:41 UTC · Verify PR 5 and the combined tree

[PR 5](https://github.com/pmenglund/rgb/pull/5) merged at `df6e54c`
before the [Pocket run](https://github.com/pmenglund/rgb/actions/runs/48606783208)
finished. Both PR checks passed. Only the five PR policy files differed
between the tested revision and the merge. The private archive matched
GitHub’s SHA-256 and 14-day retention. Both Mac players replayed both
recordings through frame 20 at the exact tested revision `a76a5ce`.

Foundation was cancelled at that merge and passed on the next main
revision `ff3e309`. Paid diagnosis stayed off. With prepared cartridges,
the local offline suite passed 693 MCP calls on that main revision and
694 on its trial merge with `906ad8b`. Both passed all 14 compatibility
cases and verified 86 evidence files. The trial used the Git tree ID as
its revision label. No hosted run used the compiler archive.

[Run record](20261210T200841Z.json) · Finished at 20:15:53 UTC
after 432 seconds.

> Integration note. The next two entries describe a local trial. The test
> used the combined tools at `7370c98`. The hosted workflow kept its reviewed
> checkout at `3f35ea5`. The December 10 deployment entry below records the
> first hosted restore.

## 2026-12-10 20:55:31 UTC · Check the combined Pocket tools

Start at `4c298a2` on `task/RP07a-integrated-checks`. Main is `ff3e309`.
Combine the reviewed compiler restore at `19108f2` with the automatic
merge guard and device reports at `8f99093`. The existing compiler pin
predates the hardware link checks. Verify that one reviewed tools
checkout can run both without changing the games or paid opt-in.

Require clean merges, a matching compiler pin, offline Linux scripted
checks, 14 compatibility cases and verified private evidence. Compare
the generated dashboards to the clean Mac baseline. Keep the candidate
separate from reviewed preparation. Stop on stale pins, different
reports or failed checks. No uploads, pushes or live investigations.

The reviewed [tools revision](../../../.github/workflows/rgb-pocket.yml)
is now `7370c98`. Its tree matches the two clean copies tested on Linux.
The networked preparation scripts are unchanged from `3f35ea5`. The
reviewed comparison step now includes RP10's device evidence checks.
The merge kept both sets of instructions and the live opt-in gates.

The compiler archive restored 88 files in 2.37 seconds from local disk.
The offline Linux run used prepared fixtures and dependency inputs.
It passed 693 MCP calls across 14 tools, checked all 156 publications
and verified 86 selected evidence files. All 14 compatibility cases
passed, with 18 report files identical to the clean Mac run. Both Mac
players verified each Linux recording through frame 20. The recording
identifies the tested Git tree, which we checked against the merge commit.

Integration QA found no outstanding issues. Workflow lint and all 10
merge-policy tests passed after the pin update. The Mac still recognized
no device or capture interface. The compiler archive stays private on
this Mac. Hosted acceleration, actual retention after a genuine failure,
live diagnosis and direct device observations remain unverified.
[Run record](20261210T205531Z.json).

Finished at 21:04:31 UTC after 540 seconds.

## 2026-12-10 21:05:05 UTC · Measure hosted preparation

I watched [PR 6](https://github.com/pmenglund/rgb/actions/runs/48619910730)
finish and compared it with [PR 5](https://github.com/pmenglund/rgb/actions/runs/48606783208)
and [PR 2](https://github.com/pmenglund/rgb/actions/runs/48618000628).
All three used the same reviewed tools at `0b05373` and built the compiler
from source. Preparing the compiler and dependencies took 94–95% of
each job, with a median of 2h 20m 44s. Everything else took 5m 24s to
8m 32s. The [local warm run](20261210T192509Z.json) used an archive
already on disk. Hosted restore time remains unmeasured.

All three passed and GitHub assigned their recordings 14 days of retention.
The 30-day check still needs a genuine failed run with a recording.
[Run record](20261210T210505Z.json).

Finished at 21:26:39 UTC after 1294 seconds.

## 2026-12-10 22:08:00 UTC · Deploy the private compiler cache

[PR 7](https://github.com/pmenglund/rgb/pull/7) tested the
[private compiler prerelease](https://github.com/pmenglund/rgb/releases/tag/pocket-sm83-linux-09f8570-v1)
on a hosted Linux runner. The [preparation log](https://github.com/pmenglund/rgb/actions/runs/48660117357/job/149558451933)
confirmed the restore before the PR checkout. Compiler and dependency
preparation took 2m 14s. The median of the three earlier successful
runs was 2h 20m 44s. The full job took 9m 20s, down from 2h 29m 08s.
This comparison covers one cached run and excludes queue time.

All 14 public cases passed. Verified 86 files and replayed both games
through frame 20 in both Mac players. The automatic merge job reported
uncertain mergeability. After GitHub reported a clean merge and all
checks passed, merged the tested head as `8fc7479`. The trees matched.
[Foundation](https://github.com/pmenglund/rgb/actions/runs/48662530181)
passed on main. The paid live job stayed paused.
[Run record](20261210T220800Z.json).

Finished at 22:31:04 UTC after 1384 seconds.
