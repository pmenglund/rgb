# Build RGB Pocket for interactive play and automated testing

An RGB developer should be able to light the lantern in a handheld-style Mac window, then ask Codex why a door looked closed in a recent frame. The same Rust engine must let Codex reproduce the problem without a window on Linux and replay the exact run on a Mac.

| Review | Details |
| --- | --- |
| Status | accepted |
| Author | Codex |
| Created | 2026-12-08 |
| Progress updated | 2026-12-10 UTC |
| Accepted by | Martin Englund |
| Accepted on | 2026-12-08 |
| Sources | [INTENT.md](INTENT.md) and [SPEC.md](SPEC.md), both accepted by Martin Englund on 2026-12-08 |

## Outcome and boundaries

**First playable release.** Run the Rust Lantern Room and Pressure Plate cartridges, including inspected and deliberately faulty Pressure Plate builds. Demonstrate R1–R6 and R8 from the [specification](SPEC.md) in the console and applicable headless modes. Require the existing regression checks, real MCP protocol tests, a live Codex run and cross-host replay. A missing live result leaves R5 pending.

**Compatibility beyond the demonstration.** R7 needs independent tests and playable third-party examples for the original Game Boy (DMG) and Game Boy Color (CGB), with separate device evidence where available. The first games cannot establish complete compatibility. Keep audio output, persistent saves, extra cartridge controllers and CGB execution out of the first demonstration. No direct memory editing, rewind, replacement of the GBVM runtime, default launcher switch or public release is planned.

## Plan layout

This is the single implementation plan. The integration owner maintains the progress, discoveries, decisions and outcomes here from the per-task journals. The accepted sources were untracked at baseline `b62cd30408e35a3a8e18588dd052025c2b8ea77f`. Make all three documents available in each authorized implementation checkout. A worktree created from that commit alone lacks them. Verify these SHA-256 values before reusing the review.

    bdad695b0102daf44cef45a27614191088133c9b3700ded326b27eef9a8e6838  docs/initiatives/rgb-pocket/INTENT.md
    fe422b09bcf7aaf5118f6770e54f1a02e5f74d03200d0b52a0afe2e6f2c645e2  docs/initiatives/rgb-pocket/SPEC.md

## Progress

- [x] 2026-12-09 01:58 UTC · Checked the accepted source pair, repository baseline and destination.
- [x] 2026-12-09 01:59 UTC · Checked workspace metadata, archived inspection evidence and game reference counts.
- [x] 2026-12-08 · Martin Englund accepted the plan.
- [x] [RP00](../../journal/RP00/PROGRESS.md)–[RP02](../../journal/RP02/PROGRESS.md) · Prepared reproducible inputs, checked the [CPU](../../journal/RP01/PROGRESS.md) and matched 66 Lantern Room frames and 20 Pressure Plate checkpoints.
- [x] [RP03](../../journal/RP03/PROGRESS.md)–[RP04](../../journal/RP04/PROGRESS.md) · Verified history, replay and the exact frame that published the open latch.
- [x] [RP05](../../journal/RP05/PROGRESS.md) · Exercised the 14 MCP tools, including control handoff, observer access and reconnects.
- [x] [RP06](../../journal/RP06/PROGRESS.md) · Launched both production cartridges and verified the Mac controls, display, history, replay and MCP integration in automated checks.
- [ ] RP06 · Open both cartridges through the system picker and drag the window by its top edge in an unlocked Mac session.
- [x] [RP07a](../../journal/RP07a/PROGRESS.md) · Passed the hosted offline PR checks and replayed both Linux recordings in both Mac players.
- [ ] RP07a · Verify the expiry of a hosted failure artifact and record the private location of any selected milestone.
- [ ] [RP07b](../../journal/RP07b/PROGRESS.md) · Paid execution paused by the owner. Live diagnosis and both Mac replays remain pending.
- [x] [RP08](../../journal/RP08/PROGRESS.md)–[RP09](../../journal/RP09/PROGRESS.md) · Passed ten [DMG](../../../compatibility/rgb-pocket/dmg-results/DASHBOARD.md) and four [CGB](../../../compatibility/rgb-pocket/cgb-results/DASHBOARD.md) cases. Tested the private runner with synthetic inputs.
- [x] [RP10](../../journal/RP10/PROGRESS.md) · Prepared six diagnostics and checked the hardware observation format.
- [ ] RP10 · Record direct observations separately for each available device and mode. All four [device comparisons](../../../compatibility/rgb-pocket/hardware.json) remain pending.

## Surprises and discoveries

The [Rust host](../../../crates/rgb-host/src/lib.rs) feeds scripted inputs to a game VM. It cannot execute cartridge machine code. The new emulator must execute the SM83 processor instructions in the ROM. The [current launcher](../../../tools/rgb_screen.py) samples PyBoy at most ten times per second, which can miss a transition. Its PNG is valuable reference evidence but cannot drive the display or history.

The [Lantern oracle](../../../tools/demo-oracle.py) takes the 66 expected frames from P01 and the current cartridge identities from [the selected VM revision](../../../reference/vm-revision), currently V04. The trace and production builds have different hashes. Use the production identity for the playable game. [Pressure Plate](../../journal/P02/replay.json) has 20 checkpoints, including the starting room. [P05](../../journal/P05/PROGRESS.md) caught a one-frame false alarm when an open latch was paired with the preceding closed image.

## Decision log

**2026-12-08 · Use three complementary game collections.** Run license-reviewed open-source games and original Rust diagnostics in CI alongside independent test suites. Test authorized commercial ROMs separately on the owner’s infrastructure. Each Rust example should teach one hardware behavior and make failures easy to reproduce.

**2026-12-08 · Keep evidence for publication.** Retain sanitized diagnostics and gameplay recordings for successful and failed runs. Preserve selected milestones indefinitely in a private archive. Publication requires separate owner approval.

**2026-12-08 · Defer live Codex authentication.** Proceed with scripted MCP tests and replay without provisioning model credentials. Keep per-session emulator permissions in force. Live R5 acceptance stays pending until the trusted post-merge job runs successfully.

**2026-12-09 · Protect the live credential and pause paid runs.** The owner moved the key to the main-only `rgb-pocket-live` environment and authorized the merge with the paid check skipped. The [workflow](../../../.github/workflows/rgb-pocket-live.yml) requires explicit opt-in. The [post-merge job](https://github.com/pmenglund/rgb/actions/runs/48467015604) was skipped.

**2026-12-08 · Accepted product choices.** Use one Rust engine, a SwiftUI and AppKit console, headless macOS and Linux sessions, read-only inspection by default and explicit session control. Keep configurable history in host memory. Start with the proposed ten seconds of emulated time and measure memory use. Test offline on each PR and with Codex after every merge to `main`. Compare hardware results independently.

**2026-12-08 · Proposed build isolation.** Add dependency-free engine and target crates to the existing [Cargo workspace](../../../Cargo.toml), keeping Rust 1.75 compatibility and the version 3 root lockfile. Put host packages with external dependencies in a nested `pocket/Cargo.toml` workspace with its own lockfile. The [root alias](../../../.cargo/config.toml) is locked and offline, the [foundation image](../../../tools/Dockerfile.verify) starts with an empty Cargo home, and the [fault-injection build](../../../tools/build-trace-mutant.sh) copies only the root manifests and `crates/`. Isolating host dependencies preserves those checks without raising the existing compiler floor. Use explicit host manifest paths in every Pocket script. Keep root lockfile generation on the supported Cargo version and check a clean Rust 1.75 build.

## Implementation steps

All paths below are relative to the repository root. RP identifiers name proposed tasks. Claim one at a time in an isolated `task/RPxx-slug` checkout under [AGENTS.md](../../../AGENTS.md). Coordinate shared manifests, schemas and [xtask dispatch](../../../crates/xtask/src/main.rs) with the integration owner. Each step includes a completion check. Commands marked **new** are interfaces to implement in that step, not commands that already work.

### RP00 · Establish the baseline and inputs

**Depends on plan acceptance and authorization to implement.** Run the existing checks below. Record the exact compiler, packager, PyBoy and native tool versions. Add `reference/rgb-pocket.json` for the startup profile, tool and dependency pins, source hashes and license records. Add `compatibility/rgb-pocket/` for schemas and small test manifests. Define versioned observations, replays, the named inspection descriptor and sample success and failure records before separate clients consume them. Keep proprietary inputs out of distribution packages.

Create `pocket/Cargo.toml` and its first host package `pocket/session`. Pin a tested host toolchain, a Rust MCP implementation, JSON serialization, SHA-256 and PNG dependencies only after license and build review. Keep the engine independent of these libraries. Add new `tools/pocket/` scripts and register each verifier under `SCRIPT_TASKS` as its owner lands. Use `RGB_POCKET_FIXTURES` to select a fixture directory, defaulting to `target/rgb-pocket/fixtures`. Use a unique per-run evidence directory. Require a manifest with ROM role, SHA-256, descriptor digest where applicable, build revision and source identity. Missing inputs must stop the relevant check with a useful reason.

**Complete when** existing checks still pass, the two workspaces resolve independently with locked dependencies in a clean offline run after preparation, and the manifest validator rejects a swapped or corrupt cartridge. Verify that the root fault-injection workspace still builds. Record any unsupported toolchain as a prerequisite failure.

### RP01 · Execute DMG instructions and cartridge reads

**Depends on RP00.** Add `crates/rgb-emulator/` to the root workspace. In its cartridge, CPU, bus and timing modules, implement validated cartridge entry with deterministic startup state, registers and flags, instruction and interrupt timing, timers, address mapping and joypad selection. Start with the flat 32 KiB Pressure Plate cartridge and the eight-bank 128 KiB MBC5 [Lantern cartridge](../../../tools/package-demo.py). MBC5 selects which ROM bank is visible in the switchable address range. Exercise the mapping with distinct bytes in each bank since the packaged example pads extra banks. Validate before replacing an active game. Report faults with the program counter and last frame.

**Complete when** `cargo test --locked --offline -p rgb-emulator` **(new package)** passes instruction, timing, bank, reset and invalid-header cases, including unsupported CGB-only mode. Check that a small original test program reads buttons and triggers a timer interrupt. No title, digest or expected image may drive emulated behavior.

### RP02 · Produce complete frames and play both games headlessly

**Depends on RP01.** Add LCD and pixel rendering to the engine and a headless executable in `pocket/session`. Model tile data, scroll, palettes, scanlines, display enable and the VBlank interrupt. Freeze the 160 × 144 image after the last visible line. At the end of vertical blanking (VBlank), before the next visible line, record the machine state for that picture. Next-frame video writes can already be in memory. Expose an advance operation that accepts held buttons, cancellation and a finite emulated-cycle budget, returning a completed picture or the actual fault or stopping cycle. Keep frame numbering at one for the first completed picture. Test LCD-off initialization, permanent LCD-off timeout, cancellation and recovery.

Add `tools/pocket/verify-games.sh` and a comparison harness using the [Lantern](../../../tools/test-demo.py) and [Pressure Plate](../../../tools/test-pressure-plate.py) routes. Align only at each test’s room-ready condition. Compare per-frame map and completed pixels independently, including the Lantern interrupt and held-start cases. Normalize DMG grayscale bytes for historical hashes and preserve RGB hashes separately. Report startup differences. Retain both sides at the first mismatch.

**Complete when** `cargo xtask verify-pocket-games` **(new)** matches the 66 Lantern frames and all 20 Pressure Plate checkpoints using real ROM execution. A deliberately changed pixel and a shifted input must fail at the expected checkpoint. Do not retime the oracle to obtain agreement.

### RP03 · Own a session, record inputs and retain recent frames

**Depends on RP02.** In `pocket/session/src/`, give one worker ownership of the machine. Route UI, replay and MCP commands through that worker. Identify session, run and request separately. Start paused with all buttons released. Apply the full button mask in the [existing order](../../../tools/test-demo.py) at the next interval, including the initial interval. Handle LCD-off requests at bounded cycle checkpoints. Log applied masks with frame and cycle. Reject stale runs and duplicate side effects, reserve pin space before stepping and report partial progress after cancellation.

Publish immutable snapshots containing the [specified identity, screen, machine and game fields](SPEC.md#captures-and-named-game-objects). Read emulated memory from the captured mapping without triggering device I/O. Share immutable pages and pixels across frames. Encode PNGs after releasing the machine lock. Keep every observation in a ring bounded by emulated time. Make pinning atomic with eviction and bound pins per client. Paginate history by absolute frame and input logs by cycle. Reject stale handles after reset. Export versioned replay inputs and checkpoint evidence separately from volatile history.

**Complete when** `cargo xtask verify-pocket-session` **(new)** proves repeatable stepping, held and released inputs, pause, concurrent readers, duplicate requests, history disabled, eviction during paging, pin exhaustion, pin survival and reset. Verify `not_ready`, `frame_evicted`, `capture_expired` and `no_completed_frame`. Compare memory while the ring fills and wraps, then compare normal and accelerated replay with history on and off. Reject mismatched ROM, descriptor or startup profile. A deliberately altered record must identify its first differing checkpoint.

### RP04 · Prove named objects belong to the displayed frame

**Depends on RP02 and RP03.** Add `crates/rgb-inspect/` for the allocation-free `no_std` publisher and `pocket/session/src/inspection.rs` for decoding. Generate Rust field writes and a version 2 descriptor from one game declaration. Resolve the final symbol, size and cartridge hash using the [existing packaging checks](../../../tools/game_inspection.py). Keep the two fixed slots, selector written last, explicit integer and Boolean encodings and fixed work RAM limits. Decode version 1 under `game` with original field names. Reject invalid offsets, overlaps, duplicate names, overflow, invalid types, selectors, Boolean bytes and wrong digests. Machine inspection must remain available with a specific explanation for missing game values.

Build the named and missed-redraw variants in separate temporary copies of [Pressure Plate](../../../examples/pressure-plate-rom/src/lib.rs). Extend the [workspace preparation script](../../../tools/prepare-target-workspace.sh) and [starter generator](../../../crates/xtask/src/starter.rs) to carry the optional declaration and publisher for the new build mode. Generate the inspection dependency and matching lock in the isolated inspection build only. Keep the ordinary manifest, production ROM identity, PyBoy `./play --inspect` and version 1 artifacts intact. Exercise a relocated starter and an added field with no host code change.

**Timing experiment.** Instrument writes in the emulator bus, recording frame, cycle, LCD phase, slot bytes and selector. The game must publish the position and latch for the picture just completed. Accept exactly one commit in its VBlank with every field written since the preceding boundary. Test unchanged values, rollover, late, missing, partial and multiple commits. Expose unavailable state for an invalid publication. If the generated writes miss the window, stop R4 and R5, inspect the trace and reduce or move preparation work while preserving the commit rule. Escalate any required contract change.

**Complete when** `cargo xtask verify-pocket-inspect` **(new)** validates the four fixture roles and compares every transition frame with the [P05 controls](../../../tools/test-game-state.py). From the starting room press Right, release, then Down. Both games must first report `player=(7,9)` and `door.open=true` with the player on the switch. The 8 × 8 door at tile (9,8) must show bars only in the faulty game. All other pixels match. Cross the doorway in the control and recover the two transition frames through history. Confirm no inspection symbol, storage or publication writes in the ordinary build.

### RP05 · Connect Codex and enforce session permissions

**Depends on RP03 and RP04.** Add `pocket/mcp/` for the Rust Model Context Protocol (MCP) server and `pocket/session/src/local.rs` for private console connections. A trusted launcher selects allowed projects, ROM IDs and observer or controller access. The server owns its headless runner or attaches to one explicitly selected console over an owner-only Unix socket. Keep standard output exclusive to protocol messages. Authenticate each connection, isolate credentials from tool data and enforce rights again when the worker executes a request. Reject arbitrary paths, commands, host-memory access, oversized messages and wrapping ranges.

Implement the [tool contract](SPEC.md#local-mcp-interface-and-session-ownership) for `sessions`, `history`, `capture`, `screen`, `read_memory`, `list_objects`, `get_object`, `release_capture`, `replay_log`, `start`, `set_buttons`, `pause`, `step_frame` and `resume`. Return typed results, PNG image blocks and actionable errors. Support multiple observers and one explicitly granted controller. Revoke queued commands, clear automated input and pause on controller loss. An observer disconnect must leave play unchanged. Clean up the owned runner on end of input.

**Complete when** `cargo xtask verify-pocket-mcp` **(new)** drives a real stdio subprocess with a scripted client and exercises attachment to a private test session. Check ordinary and instrumented ROMs, exact-frame reads, both door variants and full pause, step, resume and replay behavior. Issue direct unauthorized calls, switch runs, race controllers, repeat a step after a lost response, revoke control with queued input and disconnect a slow observer. Compare a read-only session to an untouched replay. No double advance, leaked credentials, unintended pauses or input changes are acceptable.

### RP06 · Deliver the handheld Mac console

**Depends on RP03 for rendering and RP05 for integrated acceptance.** Add `pocket/ffi/` as a Rust static library with a checked C header for opaque session and capture handles, input, frame copies, errors and release. Test buffer lengths, lifetime, repeated teardown and error handling from C. Build it for the selected Mac architecture in a reproducible Xcode build phase. Add `apps/RGBPocket/RGBPocket.xcodeproj`, a shared `RGBPocket` scheme and Swift tests. AppKit owns window behavior and focus. SwiftUI draws original RGB artwork, a bezel, D-pad, A/B and Start/Select. Scale nearest-neighbor in integer device pixels. Show effective input, support accessible keyboard and pointer controls and clear held buttons on lost focus or cancellation.

Expose the existing session for local inspection. Keep access read-only until the player hands over control. Provide a way to reclaim control without mixing manual and automated input. Support opening a local ROM and importing a replay with the same engine and startup profile. Keep all debugger controls off the play surface.

**Complete when** the Mac checks below pass, including opening Lantern Room without Codex, lighting the lantern, resizing and closing the window, handling a rejected ROM without losing the running game and inspecting an active game from Codex. Attach screenshots at two window sizes and a keyboard and accessibility review. Confirm history and a paused frame remain inspectable while the chat disconnects and reconnects using fresh handles.

### RP07 · Integrate verification and roll out the player

**RP07a depends on RP05 for Linux and RP06 for Mac.** Add `tools/pocket/verify.sh` and `cargo xtask verify-pocket` **(new)** to aggregate the host, games, session, inspection and scripted MCP checks. Add `.github/workflows/rgb-pocket.yml` alongside [foundation CI](../../../.github/workflows/foundation.yml). On every pull request, prepare locked dependencies and reviewed build tools, build fixtures from the checkout in an isolated job and run the real scripted checks without network access, model credentials or hardware. Use a writable temporary target and evidence directory with a read-only source mount. Provision the [pinned compiler](../../../reference/rust-target.json), cargo-gb and target dependency cache separately from the foundation image. Prove a cold setup before reusing a cache keyed by platform, pins and lockfiles. The network-disabled job uses the prepared inputs. Missing fixture roles fail the check explicitly.

**RP07a is complete when** a clean PR passes offline, representative gameplay, authorization and replay regressions fail their intended checks, and the scripted Linux replay matches in both Mac modes. Verify the evidence manifest and retention rules below for passing and failing runs. Document the opt-in runner in [README.md](../../../README.md) and the [starter guide](../../../examples/pressure-plate-rom/starter-guide.md). Retain the existing launcher and oracles.

**RP07b is deferred.** Once the owner selects authentication, enable a separate trusted `.github/workflows/rgb-pocket-live.yml` for every merge to `main`. Test the exact merged revision. Use an isolated Linux runner and an owner-approved credential source. Give Codex the objective of opening Pressure Plate and diagnosing the latch against the door image. Require actual MCP calls, including pause, single-step and resume. Preserve sanitized tool outcomes, revision and client identities, game hashes, timed inputs, selected captures and verdict. Validate evidence independently against the recorded transition. Replay each run in headless macOS and through the Mac app using matching local builds. If the host builds differ, stop the comparison until the identical authorized bytes are available. Keep ROMs, private prompts, raw credentials and unapproved memory dumps out of CI artifacts.

**RP07b is complete when** the live post-merge run has matched frame numbers, raw pixels, machine fields and published values in both Mac modes. Report absent credentials or runners as pending. A scripted pass cannot close live R5.

### RP08–RP10 · Expand compatibility and report hardware evidence

**RP08 depends on RP02 and RP07a for publication of CI evidence.** Add a case manifest, comparison runner and JSON plus Markdown dashboard under `compatibility/rgb-pocket/`, separate from GBVM coverage. Review and pin applicable Mooneye and dmg-acid2 tests, images and an independently developed open-source DMG game with permission for the intended CI use. For each case record expected behavior, system and revision, exact ROM and test identity, input and startup differences. Compare the native pass signal or logical checkpoints with Pocket and pinned PyBoy. Use the same runner for the diagnostics below. **Complete when** `cargo xtask verify-pocket-compat` **(new)** produces linked results for each selected case, demonstrates third-party play beyond boot and checks the DMG diagnostics and detects a deliberately wrong reference result in a disposable test.

**Rust diagnostic games.** Add self-contained examples under `examples/diagnostics/` using the pinned target toolchain and RP04 inspection library. Begin with sprite priority and overlap, background and window scrolling, interrupts and bank switching. RP09 adds CGB palette and graphics examples. Add audio timing and save persistence cases when those features are implemented. Use temporary save data for persistence tests. Each example includes a short explanation, a deterministic input sequence, an expected visible result or test signal and named fields that explain the game’s intent. Run both regular and inspected builds. Compare their observable behavior and check the published values against an independent expectation. A diagnostic written for RGB cannot satisfy the third-party game requirement.

**Private commercial games.** Provide an opt-in local runner at `tools/pocket/verify-private.sh` during RP08. Read only an owner-selected manifest outside the checkout listing authorized local ROMs, hashes, systems and checkpoints. Compare identical bytes and inputs in Pocket and the independent emulator. Keep this collection, local paths, captures and run records outside Git, CI and publication exports. Verify separation with a disposable synthetic case and confirm the ordinary CI run needs no private files. A missing commercial game leaves its individual result pending.

**RP09 depends on RP08.** Extend the engine with a separate CGB startup profile, banked work and video RAM, color palettes, speed switching, direct memory transfers and rendering behavior exercised by the selected cases. Add reviewed CGB tests including cgb-acid2 and an independently developed open-source CGB-only game cleared for CI. **Complete when** the compatibility verifier demonstrates a color-specific interaction in that game and verifies the CGB diagnostics, reports CGB separately and repeats the DMG checks without regression. Keep timing evidence separate from static image comparisons.

**RP10 depends on RP08 and each available device, with CGB cases following RP09.** Follow the [hardware workflow](../../workstreams/HARDWARE.md). On a trusted host verify device, firmware, capture and reset capabilities and cartridge identity. No cartridge writes without explicit owner allowlisting. Stop on uncertain identity, unsafe reset or unverifiable deployment. Run the approved Rust diagnostics on available hardware. Use the same permitted ROM and comparable input, recording physical versus injected buttons and manual steps. Compare visible test IDs and logical frames. A camera timestamp cannot establish cycle timing. **Complete for each device claim** only when the dashboard links direct observations for that system. Keep unavailable Chromatic and Nintendo devices independently pending. They do not block the first playable release.

## Validation and acceptance

Run all commands from the repository root in a clean implementation checkout. The commands below are planned unless listed under observed checks. Keep the ordinary host compiler separate from the SM83 target shell.

### Existing baseline

The quickest existing check is `python3 -B tools/test-inspection-contract.py`. It validates slot selection, wraparound and the two archived image/state pairs. For the full host check use the [repository prerequisites](../../../README.md#verify-a-checkout) including rustfmt, Clippy, Python, jq, GNU Make, curl, tar and shasum. Fetch the two pinned reference archives once with network access, or reuse an already verified directory.

    export RGB_ARCHIVE_DIR="$(mktemp -d)"
    env -u RGB_ARCHIVE_DIR sh tools/verify-reference.sh --fetch-only "$RGB_ARCHIVE_DIR"
    cargo xtask verify

Expect workspace tests, formatting, lint, VM traces, corrupt-input rejection and a matching C reference ROM. Reuse the populated archive directory in the target shell. Follow [T01 setup](../../journal/T01/BUILD.md) with [the pinned toolchain](../../../reference/rust-target.json), stage-one rustc and cargo-gb on PATH, LLVM tools, the Cargo dependency cache and `RGB_EMULATOR_PYTHON` pointing to the pinned Python 3.13 environment with PyBoy and SDL. Prepare each example’s locked dependencies before offline builds. Leave `RGB_EVIDENCE_DIR` unset for the default paths.

    sh tools/check-target-toolchain.sh
    cargo fetch --locked --manifest-path examples/demo-rom/Cargo.toml
    cargo fetch --locked --manifest-path examples/pressure-plate-rom/Cargo.toml
    cargo xtask verify-demo verify-pressure-plate
    cargo xtask verify-live-screen verify-starter

The first pair produces `target/p01/rust/lantern-room.gb` and `target/p02/pressure-plate.gb` and checks reproducible behavior and deliberate faults. The second checks live images, a relocated and edited starter and both P05 builds. [verify-starter](../../../tools/verify-starter.sh) already runs the game-state check. Use `cargo xtask verify-game-state` for an isolated rerun. The P05 temporary ROMs disappear after the test. RP04 must package its own variants. The separate `cargo xtask verify-target` boot check currently has a reviewed digest only for Apple Silicon. Do not assume a Linux boot result.

### New checks to provide

RP00 adds `tools/pocket/fixtures.sh` to copy and verify the two production inputs, then RP04 adds named and faulty builds. Run it in the target shell after the original builds.

    sh tools/pocket/fixtures.sh

Carry its manifest and exact local bytes into the isolated host job. In the host shell with the pinned Pocket toolchain, prepare the nested workspace dependencies before disabling network access. Make every new verifier fail on missing required fixtures or an empty test selection. The aggregate invokes the individual checks, so focused work can use just the relevant row.

    cargo fetch --locked --manifest-path pocket/Cargo.toml
    cargo metadata --locked --offline --format-version 1 --manifest-path pocket/Cargo.toml
    cargo fmt --manifest-path pocket/Cargo.toml --all --check
    cargo test --manifest-path pocket/Cargo.toml --workspace --locked --offline
    cargo clippy --manifest-path pocket/Cargo.toml --workspace --all-targets --locked --offline -- -D warnings

| Requirement | Owning steps and new command or check | Evidence required |
| --- | --- | --- |
| R1 | RP01–RP02, RP06 · `cargo xtask verify-pocket-games` and the Mac check | Both unmodified production games replay, the lantern lights and every control responds visibly. |
| R2 | RP03, RP05 · `cargo xtask verify-pocket-mcp` | Regular ROM returns the correct screen, registers, input and mapped bytes with a reason for absent objects. |
| R3–R4 | RP04 · `cargo xtask verify-pocket-inspect` | Named objects, independent field extension, first-transition images and bus trace distinguish the missed redraw. |
| R5 | RP03, RP05–RP07 · `cargo xtask verify-pocket`, then live and Mac checks | Scripted and live records are separate. The same Linux timeline reproduces in both Mac modes. |
| R6 | RP03, RP05 · `cargo xtask verify-pocket-session verify-pocket-mcp` | Direct calls, conflicts, disconnects and retries leave the expected machine and input state. |
| R7 | RP08–RP10 · `cargo xtask verify-pocket-compat` and authorized device comparisons | Dashboard separates open-source games, independent tests and RGB diagnostics by platform. Private records stay local. |
| R8 | RP03–RP06 · `cargo xtask verify-pocket-session verify-pocket-inspect verify-pocket-mcp` | Historical and stepped frames agree, memory remains bounded and stale pins fail predictably. |

**Private compatibility check, new in RP08.** From the repository root on the owner’s machine, run `sh tools/pocket/verify-private.sh "$RGB_POCKET_PRIVATE_MANIFEST"` with the external manifest path set. Verify that an incorrect digest stops the case before play, an authorized case reports the first differing checkpoint or a match, and the shared dashboard and artifact manifest remain unchanged.

**Mac and replay checks, new in RP06–RP07.** Require Xcode, a graphical login for UI tests and writable build and module caches. Provide `tools/pocket/replay.sh` to select the matching fixture by digest and drive the same replay through the headless executable or the app’s test harness. Stage the sanitized Linux replay at the path shown. Record which merged revision produced it.

    xcodebuild -project apps/RGBPocket/RGBPocket.xcodeproj -scheme RGBPocket -destination 'platform=macOS' -derivedDataPath "$PWD/target/rgb-pocket/DerivedData" CODE_SIGNING_ALLOWED=NO test
    sh tools/pocket/replay.sh headless target/rgb-pocket/linux/replay.json
    sh tools/pocket/replay.sh console target/rgb-pocket/linux/replay.json

Run the shared scheme from Xcode and open each production ROM. Check the recessed display, sharp pixels, resize behavior, drag and close controls, all eight accessible button names, keyboard and pointer feedback, release outside the window and loss of focus. In an inspected session grant and revoke control, then compare the first open frame in history with the Linux capture. Verify that slow image reads do not stall play.

## Risks, evidence and recovery

### Evidence retention for scripted and live runs

The following rules cover shareable cases only. Private commercial runs stay on the owner’s infrastructure. Keep test results and timings, tool versions, revision and ROM hashes, deterministic input replays, screenshots, state comparisons, sanitized MCP calls and results, and gameplay recordings for both successes and failures. Record measured token usage and estimated cost when available. Identify the pricing basis for estimates and use `null` for unavailable data. Keep compact journals and manifests in Git and large artifacts in private storage outside Git.

| Evidence | Retention |
| --- | --- |
| Successful pull request artifacts | 14 days |
| Failed pull request artifacts | 30 days |
| Post-merge artifacts, including failures | 90 days |
| Selected milestone evidence | Indefinitely in a durable private archive |
| Compact engineering journals | In Git |

Apply the post-merge rule regardless of outcome. Before routine artifacts expire, copy selected milestone evidence to the archive, verify its hashes and record the durable location in the journal. Check the manifest against actual retention and access settings. If CI storage cannot meet the policy, use private storage that can. Never publish automatically.

### Operational safeguards

For each task, open an append-only record under `docs/journal/RPxx/` following [publication guidance](../../PUBLICATION.md). Before experiments record the question, baseline, input, acceptance rule and stopping condition. Record UTC timing, versions, actual commands, outcomes, failed attempts, interventions and unavailable measurements as null. Keep compact manifests and approved records in the repository. Store large captures privately with hashes and retention metadata. Never include secrets, private prompts, proprietary ROMs or unapproved assets. Follow [licensing](../../LICENSING.md) and [third-party notices](../../../THIRD_PARTY_NOTICES.md), including the unresolved startup-logo rights. Record upstream path, revision, symbol or lines, SPDX license and retained notices for derived logic.

Review the verified diff independently before integration and run CI on the combined tree. Prioritize timing and concurrency review for RP02–RP04, permissions for RP05, UI and lifetime checks for RP06 and credential isolation for RP07. On failure preserve the first differing frame, seed, ROM identity and minimal replay. Retry infrastructure failures only after identifying a cause. Keep oracle expectations fixed. Any intentional divergence needs an explicit owner decision and architecture record.

Ship the player as an opt-in choice. If it regresses, select the existing PyBoy launcher and keep the failing Pocket result visible. On control or credential failures revoke access and stop the affected job. Isolate stale session files by run identity. Rebuild generated outputs in fresh directories and leave user game sources, prior evidence and physical cartridges untouched.

## Open decisions and evidence gaps

- **Mac window.** Both production cartridges [launched with `--rom`](../../journal/RP06/20261209T195713Z.json). The [automated checks](../../journal/RP06/20261210T055554Z.json) passed, but the Mac was locked during the hands-on check. The picker and physical window drag remain unverified.
- **Retention.** The [successful artifact](../../journal/RP07a/20261210T054520Z.json) expires on 2026-12-24 at 03:46 UTC. Select a private archive destination before retaining it indefinitely. Local failure tests verified the 30-day manifest. The only [failed hosted run](https://github.com/pmenglund/rgb/actions/runs/48428607715) ran out of disk during compiler preparation, before recording began. Check the actual expiry on the next failure that produces evidence.
- **Live R5.** Keep the paid job paused until the owner resumes it. Acceptance still requires a real Codex diagnosis on the merged revision and matching headless and graphical Mac replays.
- **Additional R7 claims.** No authorized commercial case was supplied. The Mac inventory on 2026-12-10 recognized no Chromatic USB or camera interface. Chromatic and Nintendo observations remain independent and optional for the first playable release. No cartridge writes are authorized.

## Outcomes and retrospective

**Observed during planning.** On Apple Silicon with Cargo and rustc 1.100.1, `cargo metadata --locked --offline --format-version 1 --no-deps` listed the five existing packages. The Python inspection contract passed. Reading the current demo oracle confirmed 66 frames and the V04 production identity. The Pressure Plate record contains 20 checkpoints. Xcode 27.2 and Swift 6.4.2 were present. The active shell lacked `cargo-gb`. No cartridge was built, and no Pocket implementation, live CI job or physical device was tested.

**Implementation results.** [PR 4](https://github.com/pmenglund/rgb/pull/4) merged as `61d19f9` after [Foundation](https://github.com/pmenglund/rgb/actions/runs/48444883263) and [Pocket](https://github.com/pmenglund/rgb/actions/runs/48444883237) passed. The tested tree matches the merge. The Mac verified 86 selected files and replayed both recordings through frame 20 in each player.

**What the comparison established.** [RP04](../../journal/RP04/20261209T043345Z.json) observed 156 complete publications. Both variants first reported an open latch at frame 16. Only the faulty variant still showed the closed door. The [session checks](../../journal/RP05/20261209T190945Z.json) retrieved the transition after crossing the doorway. This establishes the frame relationship for R4. R5 still needs the live investigation.
