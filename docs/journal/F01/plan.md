# F01 foundation

Start: 2026-12-08 01:35:14 UTC. Baseline: `76ad95849b3227d7e3ae95c964db3fb931e385ac`.

A new checkout should identify the same reference sources, verify the toolchain bytes, and compile C reference code with those tools. The branch owns the reference lock, source notices, workspace boundaries, hosted CI setup and this journal. Hardware, emulator execution, a Rust target compiler and the differential oracle have separate tasks in PILOT.md.

## Progress and acceptance

- [x] Confirm which release artifact GB Studio downloads. Hypothesis: the release pins its download URL and SHA-256.
- [x] Store immutable revisions and digests for the Linux CI and Apple Silicon Mac builds. Verify both archives independently.
- [x] Inventory the source and binary inputs, preserve upstream notices, and identify files requiring review before reuse.
- [x] Establish crate ownership and the contracts downstream tasks must follow.
- [x] Run the same verification command from a fresh source checkout. Test that a changed digest fails. Record actual results, independent review, and any pending hosted CI evidence.

## Decisions

Use a locked fetch so source and tool distributions stay outside RGB. Build only in temporary storage. Public release and Git metadata establish which artifact GB Studio selected. A matching archive checksum establishes its identity. A release tag alone cannot establish a bit-for-bit compiler rebuild.

Record findings in [PROGRESS.md](PROGRESS.md) and machine-readable measurements in this directory. Both platforms built and reproduced a host-specific reference ROM. The independent reviews are recorded in foundation.json. Clean-checkout verification of commit `8abbcef` passed on both platforms. The local deliverables are ready. Integration remains pending independent hosted CI. The owner chose to keep the branch local.
