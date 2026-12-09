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
