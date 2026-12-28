# OBJ06 · Adoption and distribution

The clean installation created and exported a 65,536-byte Objects game. A 120-frame idle sample had no over-budget frames. The inspection smoke route had one stretched display interval and 13 missed frames during room loading. Its samples used 48 bytes static WRAM, 1,152 bytes of art, 887 bytes of levels, at most two sprites and one sprite per line. The target kit reported its existing legacy integrity-receipt warning.

Converted copies of Relay and Relay Rules each retained the original three asset hashes and production ROM hash. Both the originals and converted copies completed the 214-step, 2,982-frame route and v1/v2 checkpoint upgrade tests. The cross-template movement, contact, save and pixel parity test passed. Save and conversion fixtures use private, disposable games. No publication, pushes, hardware, CI or installed-app replacement occurred.

See the [implementation record](../OBJ01/PROGRESS.md) for scope and the consolidated run evidence.

Both archive formats were unpacked or read directly to compare every Studio Swift source, the Objects starter, resolver and author module against the working tree. The matched installation includes a version probe for previously configured commands. The conversion tests cover nested file modification, cancellation, an unexpected build script and a renamed build script in Cargo.toml. Conversion admits the supported Relay build graph and preserves custom gameplay Rust and tests. Generated targets, Git history and unsupported build controls are excluded from this workflow.

The production idle sample used 9,197 bytes of fixed ROM and 15 bytes of static WRAM against 9,194 and 15 for Relay Rules. Both fit in 64 KiB with zero stretched idle frames. Inspection measurements include instrumentation and room loading. The two-room smoke path and the longer Relay route exercise different transitions.

## Integration follow-up

On 2026-12-28 at 22:23:18 UTC the owner requested CI, integration and a local development app update. [PR 26](https://github.com/pmenglund/rgb/pull/26) started at 32769fb. The full native Studio suite passed all 19 tests with the optional local preview and door fixtures. Camera landed in main at 45bbf55 during CI. Reconciled the four conflicts in the starter, picker, legacy CLI and guide to keep both choices and the Code label. Swift and Rust formatting checks passed. Rerun the checks on the combined tree and verify both starters before replacing the paired development apps. The PR and its merge workflows record the final CI results.

At 96b35c8, the combined Camera and Objects checkout passed 20 Studio, 10 StudioKit and 12 Pocket tests plus full target scenarios, all 1,024 Objects rule checks, 1,136 Camera frames and an isolated macOS clean install. Foundation passed after one browser timeout. Pocket, Linux CLI and Linux installation passed in CI. GitHub reported capacity issues acquiring a hosted macOS runner. Main advanced again to 5d3c510 during the queue. Combined the template lists, enabled Objects in the design importer, retained both sidebar Open in Codex paths and included the new design sources in the package. The combined release built and the native generator import test passed across all ten choices, including the new linked-project assertion. Recheck the full combined suite and CI before integration.
