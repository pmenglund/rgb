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
- Replay cycles count DMG T-cycles from cartridge entry. Apply changes in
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
The networked phase prepares a fresh compiler, packager,
target dependencies and host dependencies. Separate containers build
cartridges and test the player with networking disabled. Each sees a
read-only checkout. Only the fixture builder sees the SM83 toolchain.
There is no shared cache, model credential or device. To run the same
sequence on Linux x86-64 with Docker, choose a new scratch directory.

```sh
work=$(mktemp -d)/pocket
sh tools/pocket/ci.sh prepare "$work"
sh tools/pocket/ci.sh fixtures "$work"
sh tools/pocket/ci.sh verify "$work"
sh tools/pocket/ci.sh evidence "$work" 0
```

For a failed verification use 1 in the last command. A failed preparation
cannot produce a recording. Inspect the failed step before retrying in a new
directory. The verifier prints the local `share` directory. Only its verified
contents may enter private Actions storage. Keep `raw`, build directories,
ROMs, MCP invitations and local memory dumps private. Scripted observations
carry the SHA-256 of the mapped bytes in place of a memory file. Replay checks
that digest, the raw RGB pixels, machine fields and game values at each frame.

Extract a verified recording into a new directory. From the same revision
with matching local fixtures on macOS, run the following for both roles.

```sh
bundle=target/rgb-pocket/linux
python3 -B tools/pocket/evidence.py verify "$bundle" 0
for role in named faulty; do
    sh tools/pocket/replay.sh headless "$bundle/$role/replay.json"
    sh tools/pocket/replay.sh console "$bundle/$role/replay.json"
done
```

Use a graphical login for the console. A missing local ROM or mismatched
descriptor, build or startup profile stops the comparison. Never upload a
cartridge to make the comparison work. Keep successful PR evidence for 14
days, failures for 30 days and any future post-merge evidence for 90 days.
Before expiry, copy selected milestones to owner-approved private storage,
verify hashes against the manifest and record the durable location in the
task journal. No automatic publication or live Codex job is enabled.
