# I02 · Optimized VM in the Cargo workflow

The two reviewed VM fixes now share a checkout with `cargo xtask`. The original pilot and profiling commands run their frozen source from the local Git repository. [Plan](plan.md)

On Apple Silicon, `cargo xtask verify-demo verify-benchmark verify-target-vm verify-viability` rebuilt the game and reproduced the V04 measurements. Both replay builds matched the original 66 frames. The production lantern frame took 15,804 active cycles in Rust and 6,880 in C. The worst conservative bound was 15,868 cycles. All memory gates passed. Copying eight words took 172,936 cycles and the stack workload took 206,116, both above the approved 56,179. [Fresh replay and benchmark evidence](replay-and-benchmarks.json)

The original pilot package and profile use the pre-optimization ROM. Their Cargo commands extract the versioned source into a temporary directory. An initial check exposed a virtualenv path being resolved to the system interpreter. Preserving the executable symlink keeps the pinned emulator dependencies available.

The Cargo migration commit rebuilt the old ROM but produced a different evidence ZIP because the package includes repository documents. Pinning the two historical commands to the actual I01 and B02 publication commits restored the original archive checksum and both profiling controls. The new receipt matched the [published receipt](../I01/delivery-receipt.json) byte for byte, including the checksum of the 260-file archive.

The local Linux CI run used the existing verification image and pinned emulator wheels with networking disabled. The reference build, Cargo workspace tests, C oracle replay, inventory checks, generated parity cases and deliberately broken runtime all produced the expected results.

QA independently recalculated the V04 report hashes and checked the resolved documents and historical reproduction commands. No material issue remained.

Local verification closed at 2026-12-08T16:22:57Z. Elapsed time was 441 seconds. Active time was unavailable. Cloud and physical Chromatic verification are pending. [Usage record](token-usage.json)
