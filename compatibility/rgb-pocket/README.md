# RGB Pocket inputs and records

[production.json](production.json) identifies the two exact builds reproduced at
the recorded Git revision. Each source path is relative to that tree. Rebuilding
identical bytes in a later checkout preserves this baseline identity. Review
changes against the selected VM journal and P02 before updating the pins.
Neither production cartridge has a descriptor. Keep all ROMs local.

Run from the repository root. In the [target environment](../../docs/journal/T01/BUILD.md)
with the reference archives prepared, run the following commands.

```sh
cargo xtask verify-demo verify-pressure-plate
sh tools/pocket/fixtures.sh
```

The script stages both images and a manifest under `target/rgb-pocket/fixtures`.
Use the same `RGB_POCKET_FIXTURES` override in both shells if moving the inputs.
Use an empty or new directory. A second run checks existing contents.

Switch to the ordinary host compiler pinned in [rust-toolchain.toml](../../pocket/rust-toolchain.toml).
When using rustup from the root, set `RUSTUP_TOOLCHAIN=1.100.1` in the environment.
Only the first fetch requires registry access.

```sh
cargo fetch --locked --manifest-path pocket/Cargo.toml
cargo test --locked --offline --workspace --manifest-path pocket/Cargo.toml
cargo xtask verify-pocket-baseline
```

Each run prints its own directory under `target/rgb-pocket/evidence`. The host
checks the supplied manifest against the compiled production record and hashes
the actual files. Deliberate failures use disposable copies. Keep local build
logs private, as they can contain absolute paths.

## File contracts

[JSON Schema](contracts.schema.json) defines the structure of each record.
The [observation](observation.json), [replay](replay.json), [descriptor](named.inspect.json)
and [failure](failure.json) are synthetic examples. The descriptor digest is
real. Repeated digits stand in for ROM, initial-state and screen hashes.
Image and memory paths illustrate sibling artifacts and have no backing files.

- Observations count completed frames from one. Hash row-major 160 × 144 RGB8
  bytes before PNG encoding. A mapped snapshot has 65,536 bytes in address order.
  Unavailable ranges are inclusive and take precedence over backing bytes.
- Replay cycles count base-clock LCD dots from cartridge entry. Apply changes in
  increasing cycle order after the indicated number of completed frames.
  Bits 0–7 are Right, Left, Up, Down, A, B, Select and Start. A checkpoint
  references a separate observation. Compare the startup and content identities
  before execution and omit volatile handles from checkpoint comparisons.
- The v2 descriptor places the selector at `address`, then two consecutive slots.
  Each field offset is relative to a slot. The counter occupies two little-endian
  bytes. The writer commits the inactive slot last with 0xa0 or 0xa1.
  Consumers must check bounds, unique names, non-overlap, ROM identity and
  publication freshness as specified in [the design](../../docs/initiatives/rgb-pocket/SPEC.md#captures-and-named-game-objects).
  V1 descriptors retain the original flat format.
- A failure describes the actual stop. A frame timeout can leave the cycle
  counter ahead of the last complete frame.

The schema check needs no ROMs. Prepare a separate Python 3.13 or 3.14
environment on Apple Silicon or Linux x86-64 before going offline.

```sh
python3 -m venv target/rgb-pocket/schema
target/rgb-pocket/schema/bin/python -m pip install --require-hashes --only-binary=:all: -r tools/pocket/contract-requirements.txt
PATH="$PWD/target/rgb-pocket/schema/bin:$PATH" cargo xtask verify-pocket-contracts
```

## Scripted PR check and replay

After preparing the host dependencies and Python environment above, run
`cargo xtask verify-pocket` from the checkout. For a fresh target build
without PyBoy or the C oracle, run `sh tools/pocket/build-fixtures.sh /path/to/new-build`
in the SM83 shell first and set `RGB_POCKET_FIXTURES=/path/to/new-build/fixtures`
in the host shell. This builds both production games, the named, missed-redraw
and extended fixtures and their matching descriptors. Keep the production
checks and the PyBoy launcher available for independent comparisons.

The [PR workflow](../../.github/workflows/rgb-pocket.yml) uses one disposable
Linux runner. A separate checkout pins the reviewed preparation scripts and
artifact verifier. Review workflow changes and pin updates together. Update
the reviewed revision when changing dependencies, schemas or tool versions.
The networked containers receive manifests, locks, empty Cargo targets and
compiler setup scripts. The PR checkout arrives after dependency preparation.
Both the private PR job and the protected live job use the same
[download script](../../tools/pocket/prepare-pr.sh) to fetch the Linux
x86-64 compiler archive from the owner repository. The script drops its
read-only token before calling the build scripts. When the archive is
unavailable or the inputs have changed, it builds the compiler from source
in a fresh Docker volume. The cold build passed locally with eight CPUs
and 16 GB of memory. A 2 GB VM ran out of memory building LLVM.

[The pin](../../reference/pocket-compiler.json) covers the platform, Rust
and LLVM revisions, target image, build and export scripts, and lockfiles.
The runner checks the entire archive's SHA-256 before unpacking. A bad
digest stops the job. The compiler is installed after networked setup and
mounted read-only for the offline cartridge builds. Cargo dependencies,
cargo-gb, games, tests and evidence are prepared afresh. A newer run for
the same PR cancels the old run.

To reproduce the cold path with Linux x86-64 containers, choose a new
scratch directory. For the fast path, supply the pinned archive as the
third argument to `ci.sh prepare`. Use Python 3.11 or later on the host.

```sh
work=$(mktemp -d)/pocket
(
    set -e
    sh tools/pocket/ci.sh prepare "$work"
    sh tools/pocket/ci.sh fixtures "$work"
    check_status=0
    comparison=skipped
    sh tools/pocket/ci.sh verify "$work" || check_status=$?
    if [ "$check_status" = 0 ]; then
        comparison=success
        sh tools/pocket/ci.sh compatibility "$work" || comparison=failure
    fi
    sh tools/pocket/ci.sh evidence "$work" "$check_status" "$comparison"
    test "$comparison" = success
)
```

To refresh the archive, run two clean preparations and compare their
exports. Use a Git checkout of the pinned Rust fork with its LLVM submodule
for the upstream notices. The packaging command writes a new archive and
prints the proposed pin. It never uploads anything.

```sh
python3 -B tools/pocket/pack-compiler.py "$first/tools/rust-z80" \
    "$second/tools/rust-z80" "$rust_source" sm83-linux-amd64.tar.gz
```

Verify the refreshed pin and rebuild all fixtures before approving a new
private release tag in [the download script](../../tools/pocket/prepare-pr.sh).
Review the script, pin and workflow checkout revision together. Store only
the compiler export and its notices there. Keep the archive private and
separate from PR recordings. For a forced cold check, omit the archive
argument in the local command above.

The verifier checks the scripted recording against both outcomes. The
selected manifest lists each available public case, both emulator verdicts
and the case report digest. A failure before the dashboards exist leaves
that list empty. A failed comparison keeps the complete recording for
30 days. If the job fails before it can upload a verified recording,
the private PR workflow tries to save a separate `pocket-failure-*`
artifact for 30 days. This also covers a failed recording upload.
The artifact contains only a fresh
`manifest.json` with the revision, result, retention and step outcomes.
It cannot be replayed. Check the failed step before retrying in a new directory.

Only recordings from `$work/verified` and the separate failure manifest
may enter private Actions storage. Keep `raw`, build directories,
ROMs, MCP invitations and local memory dumps private. Scripted observations
carry the SHA-256 of the mapped bytes in place of a memory file. Replay checks
that digest, the raw RGB pixels, machine fields and game values at each frame.

Extract the selected artifact from the trusted PR run into a new directory.
On macOS, check out the exact commit tested by the workflow (the PR merge
commit), prepare matching local fixtures and run this command from the root.

```sh
python3 -B tools/pocket/replay_pr.py target/rgb-pocket/linux
```

Use a graphical login for the console. The command checks the manifest
against Git HEAD, requires Linux and passing compatibility results, and
checks both ROMs and descriptors before starting either replay. It runs
both games headlessly and in the console. Each player checks the engine
build and startup profile. These checks cannot authenticate the artifact
source. For personal recordings, use [standalone replay](../../apps/RGBPocket/README.md).
Never upload a cartridge to make the comparison work.
On a differing checkpoint, both modes
report the frame and write `divergence-*.json` in a fresh `replay.*` directory
under `RGB_POCKET_EVIDENCE` (default `target/rgb-pocket/evidence`). This
private file contains the expected and actual observations, including memory
digests. It stays outside the selected artifact. Keep successful PR evidence for 14
days, failures for 30 days and post-merge evidence for 90 days.
Before expiry, copy selected milestones to owner-approved private storage,
verify hashes against the manifest and record the durable location in the
task journal. Keep all evidence private.

## Live Pressure Plate diagnosis

The [post-merge workflow](../../.github/workflows/rgb-pocket-live.yml) skips
both jobs by default. To enable paid checks for future pushes and automatic
merges to `main` in the private owner repository, set the Actions **repository variable**
`RGB_POCKET_LIVE_ENABLED` to `true`. Delete the variable or set it to
`false` to pause future investigations. Both jobs check this setting before
allocating a runner or requesting access to the protected environment.

Direct pushes use the pushed commit. The [PR policy](../../.github/PULL_REQUESTS.md)
sends a separate event for automatic merges. A read-only job checks the
PR number, owner, repository, base branch, merge actor and commit against
GitHub. If main has advanced, it verifies that the merge is an ancestor of
the event revision. Only the verified commit goes to the protected job.
A failed check leaves a private 90-day `pocket-live-pending` report with
the event revision and no accepted merge. If the policy failed after the
merge, [check for a missing dispatch](../../.github/PULL_REQUESTS.md#recover-a-missing-dispatch)
before retrying.

The protected job checks the exact commit before using that revision's
[compiler pin](../../reference/pocket-compiler.json). A failed download
allows a source build. A corrupt archive stops the job at the `toolchain`
stage, before any billable investigation. The job rebuilds the cartridges
and tests both offline before starting Codex.

The live model gets one randomly selected cartridge
under the name `plate`. It reports the first open frame and whether the door
still has bars. The checker compares consecutive frames with the original
door artwork and published latch, then replays the applied inputs on Linux.

Keep `OPENAI_API_KEY` in the `rgb-pocket-live` environment restricted to
`main`. Only the investigation step receives its value. A pinned Codex
Responses proxy reads it on stdin. The agent and stdio server run without
the key in their environments. Keep the repository copy removed. Review
all merged preparation code as trusted because the build and investigation
share a disposable runner.
Missing credentials or runner capacity leave live acceptance pending.
A failed setup produces a 90-day stage report even without a recording.

To test without a key, use a fresh scratch directory and run the `prepare`
and `fixtures` commands from the PR instructions above, then run the following.

```sh
sh tools/pocket/live.sh prepare "$work"
sh tools/pocket/live.sh test "$work"
```

The second command runs the pinned CLI, local proxy, real server and a
scripted model in a network-disabled container. It includes a deliberately
wrong answer. Offline results cannot satisfy live acceptance.

Download the private `pocket-live-<revision>-<attempt>` artifact from the
trusted run. Check its source and 90-day retention in Actions. On a Mac
with a graphical login, check out that revision, activate the Python
environment above and prepare the identical inspection builds. Run this
from the repository root with the extracted directory.

```sh
python3 -B tools/pocket/live.py replay target/rgb-pocket/live
```

This verifies the revision, selected ROM and descriptor, evidence hashes,
controls and diagnosis before starting headless and console replay. Both
must pass to close live R5. A manifest alone cannot authenticate the source.
Keep private prompts, raw transcripts, memory dumps and ROMs out of artifacts.

## Public compatibility

The [DMG dashboard](dmg-results/DASHBOARD.md) links the observations for the
[reviewed cases](dmg.json). Its [index](dmg-results/dashboard.json) hashes
each result. See the [source review](../../docs/journal/RP08/sources.json)
and [Rust diagnostics](../../examples/diagnostics/README.md).

In the pinned SM83 shell with Docker available, run
`sh tools/pocket/prepare-compat.sh`. It fetches hash-checked public inputs,
assembles Pong offline and builds both variants of each diagnostic. Use
a fresh `RGB_POCKET_COMPAT` directory for each preparation. Return to the
host shell with the same directory selected. Set `RGB_EMULATOR_PYTHON` to
a CPython 3.13 environment installed with `pip install --require-hashes
--only-binary=:all: -r tools/emulator-requirements.txt`. Run
`cargo xtask verify-pocket-compat` offline. Each run prints its own evidence
directory and exits unsuccessfully on any blocked or failing comparison.

Pocket starts at cartridge entry. PyBoy runs its replacement boot ROM first.
Each case specifies the skipped ticks and the subsequent input masks, with
zero input for a fixed frame count when omitted. Bits 0 to 7 mean Right,
Left, Up, Down, A, B, Select and Start. Mooneye must settle on its native
success registers and terminal PC for both final samples. Acid2 compares the
final two pictures against every reference pixel, with a deliberately wrong
digest as a negative control. The image check establishes no timing claim.

Pong's first PyBoy sample is white while Pocket already shows the field.
Check ball X, paddle Y, pause and OAM from picture 1 and pixels from 2.
Up moves the paddle, Start freezes play even with Down held, then Start
resumes and Down moves it back. For the Rust scenes, compare both builds
on every picture. Check absolute pixels from Pocket picture 2 and PyBoy
sample 5 after startup settles. Keep earlier samples in the records.
The scanline renderer uses fixed mode lengths. Mid-line changes, OAM
corruption during active drawing and precise DMA startup remain unverified.

## Private local comparison

Use only trusted, authorized games. PyBoy executes locally without OS sandboxing. Place the manifest and files outside the
checkout. Supply a SHA-256 for each exact file and a measured startup
interval for PyBoy. Checkpoints are one-based picture numbers.

```json
{"version":1,"cases":[{"authorized":true,"system":"DMG","rom":"local.gb",
 "sha256":"<64 lowercase hex digits>","pyboy_boot_ticks":67,
 "inputs":[0,1,0],"checkpoints":[2,3]}]}
```

Run `sh tools/pocket/verify-private.sh "$RGB_POCKET_PRIVATE_MANIFEST"`
with the same host environment. Only the case number and verdict go to
the terminal. A missing game stays pending. Unsupported cases, wrong hashes
or missing authorization block playback. The runner checks up to 64 cases,
3600 inputs and 3600 startup ticks per case. Only supported cartridges up to
128 KiB can run. The two emulators use the same verified bytes and masks.
The first differing RGB checkpoint fails the case. Keep all local inputs
and terminal records private. CI never invokes this runner.
`python3 -B tools/pocket/test-private.py` checks the boundary with a temporary
original cartridge and no user files.

## Game Boy Color

Set `RGB_POCKET_COMPAT` to the prepared directory when running
`sh tools/pocket/verify-console.sh` to exercise the CGB palette scene in the Mac UI.
The same commands prepare and check the [CGB cases](cgb.json) and produce
separate [CGB](cgb-results/DASHBOARD.md) and [DMG](dmg-results/DASHBOARD.md)
reports. See the [CGB source review](../../docs/journal/RP09/sources.json).
The private runner also accepts `"system":"CGB"` for CGB-only cartridges.
Dual-mode games retain the original DMG session profile.

Pocket uses `cgb-entry-v1` for CGB-only headers. Session time is measured
in LCD dots at 4,194,304 Hz. Each machine cycle advances four dots at normal
speed or two at double speed. The test for switching in both directions
and the HBlank transfer tests run with `cargo test -p rgb-emulator`.
The cgb-acid2 comparison expands RGB555 by replicating the high bits.
It tests the resulting picture. Exact transfer contention, the display
during a speed change, overflow status and silicon-specific
timing remain unverified.

In [GBC Conway](cgb-results/gbc-conway.json), A launches the Gosper gun.
Start pauses after one generation. Two Select presses step it, and B
clears it. An independent Life simulation checks the complete board at nine
checkpoints. Each 4×4 cell is black when dead, red at birth, yellow at
age two and green from age three. Both emulators match those checkpoints.
The scrolling menu differs on samples 5 and 9 and the partial transition
differs on 19. The report retains these differences. The startup offset
of 143 PyBoy ticks aligns the first complete menu. Audio remains untested.

## Hardware observations

The [device matrix and run procedure](HARDWARE.md) cover the Rust scenes
in the [DMG](dmg-results/DASHBOARD.md) and [CGB](cgb-results/DASHBOARD.md)
dashboards. The [comparison sheet](hardware.json) links exact regular
cartridge hashes, input masks and reference observations. All four device
and mode combinations await direct observation.
