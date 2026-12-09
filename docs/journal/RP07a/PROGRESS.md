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
