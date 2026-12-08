# V03 · Script startup

The game already initializes VM memory at boot. This step measures the effect of launching the lantern with a fresh execution context and preserving the player's globals. [Plan](plan.md)

The production lantern frame fell from 59,512 to **19,356 active T-cycles**, a 67.5% reduction. C used 6,880 on the same frame. The upper bound for the worst frame was 19,420 against the 56,179 limit. All 66 gameplay frames matched C and P01, including the tile map, pixels and interrupt cadence. The instrumented build also matched game state and the boot-held input check.

Starting a script resets its execution position and stack depth. A second script can read the first script's globals. Each push initializes the next stack slot. A full reset still clears both arrays. The reference behavior comes from MIT-licensed GBVM commit `bd6f41cc5e05cbe6601dcc7f8e2db89bed527fe3`, `src/core/vm.c`, `script_runner_init` (line 658) and `script_execute` (line 682). [Source and measurements](../B02/PROFILE.md)

All four interpreter timings reproduced B02 exactly. Copying eight words still cost 215,368 cycles and the 32-word stack workload cost 262,692. Both exceed the limit. The game occupied 43 fewer fixed-ROM bytes and the observed stack clearance stayed at 6,362 bytes. [Frame and memory measurements](demo.json) · [Interpreter measurements](intrinsic.json) · [Gate results](report.json)

On Apple Silicon with host Rust 1.100.1, run `cargo fmt --all --check`, `cargo test --workspace --locked --offline`, `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` and `make verify-vm verify-generated`. With the [pinned target compiler and PyBoy 2.9.0](../T01/BUILD.md), run `make verify-benchmark verify-demo verify-target-vm verify-viability`. The repeat builds, oracle traces and intentional fault controls passed. The viability command reproduced the two remaining CPU failures.

QA checked the launch semantics against the upstream context lifecycle and verified that the new ROM identities retain all original behavioral checks. No blocking findings.

Local verification closed at 2026-12-08T14:55:19Z. Elapsed time was 540 seconds. Active time was unavailable. Cloud and physical Chromatic verification are pending. [Usage record](token-usage.json)
