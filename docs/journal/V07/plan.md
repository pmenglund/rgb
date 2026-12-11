# V07 · Shared variable access and compact GBVM regression checks

Started 2026-12-11 19:34:03 UTC. The isolated branch `task/V07-gbvm-variable-access` starts at clean local main `e3da012fcc75dc04bbbfa1e9b3e2d12045b1a01b`. [V06](../V06/PROGRESS.md) and the B01 C builds are the controls.

## Acceptance

Using the pinned Rust-Z80 toolchain and PyBoy 2.9.0, target at most 39,568 T-cycles for copy and 3,144 and 2,840 for input across a wait. V06 used 45,804, 4,528 and 4,224. Keep stop and stack at or below 1,740 and 40,680. Retain the 56,179-cycle frame budget, observer events, ordered faults, individual physical stores, 17-instruction slices and all 66 game frames. Record remaining differences explicitly. V06 used 4,867 fixed ROM bytes and 1,675 WRAM bytes in the game and left 169 bytes in the native fixed bank.

## Progress

- [x] 19:36 UTC · Reproduce the linked V06 control, diagnostic sweep and C baseline.
- [x] Promote the nine-instruction sweep into a repeatable command with negative tests.
- [x] Measure compact variable access and scheduler changes and compare the linked images.
- [x] Verify, review and record the selected build and Pocket game identity.

## Method

Compare the costs of resolving a checked slot in place and keeping an instruction cursor local to the loop. Use disposable builds, at most four variants per hypothesis before reassessing. No workload-specific paths, unchecked indexing or changes to C oracles. Keep observable and extended cartridges on the ordered implementation. Test differential execution, compact release and lint, workspace, C controls, generated programs, native parity, target stores, game replays, viability and Pocket. Use PROGRESS.md for results and reproduction, run.json for costs, UTC window, attempts and artifact checksums, token-usage.json for available effort data. Keep binaries and logs in ignored local evidence.

## Surprises and Discoveries

The original diagnostic pins one Mac C build and V06. The Linux and Mac controls have distinct hashes and identical cycle counts.

Eleven of twelve paths improved against V06. POP rose by 40 cycles, while the complete stack workload fell by 776. Only frames 37–39 of the game changed timing.

## Decision Log

- 19:37 UTC · Support both reviewed C builds, validate the current Rust image against the selected journal and separate diagnostics from enforcement. Keep the published workload and hardware checks intact. No hosted publication or hardware run is in scope.
- 19:50 UTC · Keep JUMP before input and assignments. This costs 320 cycles on copy compared with the fastest finalist and improves JUMP by 148 cycles. Keep the 17-instruction boundary and bounds checks.
- 19:53 UTC · Use fixed V07 upper limits for all measured paths. A slower control build and a deliberately corrupted script both failed as expected.

## Outcomes and Retrospective

[Measurements](PROGRESS.md) confirm copy at 34,748 T-cycles and input at 2,968 and 2,780. The original workloads and both target scripts passed. Source `806618434caa8088822618a8929530818a0f896a` is pinned in the production manifest. The offline fixture build, Pocket suite, compatibility checks, Mac console and Xcode tests passed. QA added pass-boundary coverage and a CI check of the measured ROM digest. Both reviewers requested completed journal records. See [run.json](run.json) for checks, timings and hashes.

Finished 2026-12-11 20:00:30 UTC after 1,587 seconds. Active time and token counts were unavailable. Hosted CI and hardware remain unverified.
