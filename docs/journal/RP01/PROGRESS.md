# RP01 · Execute DMG instructions and cartridge reads

Started 2026-12-09 03:57:44 UTC on `task/RP01-dmg-core` at
`490e2f2d95f237c04af11231375f7803394b6c75`. RP00 supplies the startup
profile and reviewed cartridge identities. The hypothesis is that a
dependency-free core with a shared T-cycle clock can deliver timer and input
interrupts while preserving the root Rust 1.75 offline build.

Stop when instruction and timing tests, distinct-bank reads, reset and invalid
replacement checks pass, including CGB-only rejection, and an original program
reads buttons and receives a timer interrupt. Test with synthetic zero-filled
cartridges and keep the production ROMs out of Git. Rendering belongs to RP02.

**04:02 UTC.** The Pocket verifier hashed and loaded the same owned bytes for
each production ROM. Both header checks passed. The core needs no registry
packages. Reset reuses the immutable cartridge and clears mutable state.

**04:05 UTC.** The original test program stored 0xde after reading A, ran the
timer handler at 0x50 and returned to 0x011c. It left 0x77 and 0x99 in work RAM.
The external CPU check passed 498,000 register, memory and total cycle comparisons.
It uses flat memory, so separate mapped-bus tests cover HALT, STOP and interrupts.
The [source record](sources.json) pins the data and lists the limitations.

**04:07 UTC.** All 17 tests passed on macOS and offline Linux with Rust 1.75.
Both environments built the disposable trace mutant. The root Mac checks
reproduced the reference ROM. Production gameplay requires RP02.

To repeat the independent CPU comparison, point `RGB_SM83_VECTORS` at a
checkout of SingleStepTests/sm83 at the revision in the source record.
Run `cargo xtask verify-pocket-cpu` from the root. The verifier checks the input
tree before running the test adapter in the emulator crate.

**04:11 UTC.** Architecture review moved the comparison into the crate and
required a pinned vector tree. QA added ordered bus transfers and idle gaps
to all 498,000 comparisons and a regression for EI followed by HALT. All
18 mapped-bus and timer tests passed on both hosts. Fixed an older Clippy
warning in the test tracing path. The [run record](20261209T035744Z.json)
covers 843 seconds of wall time. CI is pending. RP02 will supply the LCD clock.
