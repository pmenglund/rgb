# RGB Studio integration

**Local development build available. Full acceptance remains pending.** See the [Mac guide](../../../apps/RGBStudio/README.md), [accepted plan](../../initiatives/rgb-studio/PLAN.md) and [machine-readable results](run.json). Martin Englund accepted the plan and requested implementation. The acceptance change is `b7c8bb5`. The local implementation through `600b723` is on `task/GE13-studio-integration`, based on the accepted documents and the newer local upstream code at `767eb3a`. No changes were made to the shared main checkout.

Work started at 03:48:52 UTC on 2026-12-27. GE13 started at 04:25:42 UTC. The integration goal was to deliver a usable pair outside the checkout and verify exact selection, private context, transactional changes, comparisons and saved-game compatibility. The hypothesis was that an immutable capture and a verified set of build inputs would preserve the author's selection across two independent apps.

## What was verified

These results describe the listed checks only. Hardware status is pending. No cartridge operation, publishing, hosted CI run, paid model request or integration into main took place.

| Requirement | Local result | Evidence and limits |
| --- | --- | --- |
| R1 | pass for the synthetic captures | [Observe](../../../tools/studio/Observe.swift) checked the first open frame in both games, exact bounds, repeat capture, display source and 34 changed pixels confined to the door. Pocket's Xcode tests checked retained frames and distinct runs. Pointer and keyboard interaction on a second display remain pending. |
| R2 | pass for the offline request, pending live | [Question tests](../../../apps/StudioKit/Tests/StudioKitTests/QuestionTests.swift) exercised one-turn payloads, excluded secrets, cancellation and reconnect. No live answer or citation score. |
| R3 | pass for routing logic, pending interactive handoff | [Studio tests](../../../apps/RGBStudio/Tests/StudioTests.swift) checked live room selection, overlapped player and door, source focus and refusal after an external module changed. The release peer hashes match. The full cross-process click-through and two-window exercise remain pending. |
| R4 | pass for the supplied cold-boot comparison | Studio's isolated test built an actual Rust repair in Docker Desktop and checked the crossing. [Six comparison cases](../../../tools/studio/compare_test.py) verified success, remaining bars, wrong build, missing input, an initial-save mismatch and missing candidate. A shifted successful transition and a compatible nonempty initial save remain pending. |
| R5 | pass for local installation, pending clean profile | Two release apps and a separate CLI installed outside the checkout. macOS reported Studio fully launched. Fresh blank, relay, guards and layers builds and tests passed through the installed CLI. Clean-profile setup, cancellation of a real setup, Finder interactions and a complete rgb dev parity pass remain pending. |
| R6 | pass for supported mappings | [Selection](../../../apps/StudioKit/Sources/StudioKit/Selection.swift) checks dimensions, source hashes and lifetime. [Live mappings](../../../apps/RGBStudio/RGBStudio/LiveBuild.swift) bind placements to room IDs, published coordinates, run and source revision. The mapping set is template-specific. Unsupported fields fall back to regions. Full moved-target and reused-slot negative coverage remains pending. |
| R7 | pass for scripted review, pending live | The review panel makes the instruction, optional images, excerpts, inputs, budget and allowed changes visible. No model tools. Scope expansion retains the instruction and requires a fresh Send. The [attended evaluator](../../../tools/studio/live.py) verified prerequisites only. |
| R8 | pass for tested persistence and rollback | Checked stale targets, injected second-file failure, external replacement, PNG bounds, group undo and redo. The [crash harness](../../../tools/studio/Crash.swift) killed a separate process at ready, three exchanges including creation of settings, and commit. It reopened twice at each boundary and preserved conflicting edits and both originals after repeated recovery. Try currently supports the pressure-plate pair. |
| R9 | pass for scoped edits and sampled positions | The helper proved only Intake's x changed from 7 to 8 and rejected column 14 at wall (16, 11). A delayed response stayed on Intake after selecting Turbine. The 214-step route passed. Tests checked 14 shared uses, rejected edits and decoded badge pixels. [Runtime scenarios](../../../tools/studio/scenarios.py) checked 16- and 32-tick patrols against the unchanged map. The full collision path and live proposal remain pending. |
| R10 | pass for the example | Checked inherited speeds [3,4,4,4], reset to all fours and the A, B, D, C defeat order with one sound despite repetition. The example exposes a fixed set of handlers and roles. Missing-handler and missing-sound expansion require more work. |
| R11 | pass for the tested layers | The two-room brush preview produced 20, 19, 24 and then 17, 0 on removal. Grouped and proposed collision changes, lock checks, new placements, switch, door destination, eight-object limit, undo, save and reopen passed. Compiled mask, playback, frame order and tick duration checks passed. A manual comparison of exported guides remains pending. |
| R12 | pass for budget samples | The [crowd fixture](../../../tools/studio/crowd.py) checked 10 → 11 → 10 on line 40, slots, coordinates, art bank and identical first and last reports. Tested missing values, incompatible modes and routes, malformed reports, illegal shade 4 and a named 17,920-byte art group exceeding 16,384 bytes. Samples are observations only. General attribution and paired candidate budget deltas remain incomplete. |

## Demonstrations

| Exercise | Result |
| --- | --- |
| Door | Offline capture, source and isolated repair passed. Attended handoff and live scoring pending. |
| 1 · Native editor | Studio, CLI, package and startup checks passed. Full interactive clean-profile pass pending. |
| 2 · Intake move | Scoped scripted move and route passed. Live move pending. |
| 3 · Shared art | Shared uses, explicit expansion and discard passed locally. |
| 4 · Invalid or stale selection | Rejection, external replacement and scope tests passed. |
| 5 · Shared Rust behavior | Uninterrupted sampled clock and position tests passed. Complete collision comparison pending. |
| 6 · Player PNG | Bounded decoded pixels and CLI build passed. Interactive visual confirmation pending. |
| 7 · Guards | Properties, links, reset and compiled event checks passed. |
| 8 · Layers and cartridge | Grouped edits, runtime animation, baseline restoration and scanline pressure passed. |

## Verification and review

- The combined `cargo xtask verify-studio` run used the target CLI, private door fixtures and isolated preview. All nine Studio Xcode tests, four shared Swift tests and the scripted scenarios passed. Eleven Pocket Xcode tests passed. The native CLI passed 37 unit tests and eight integration tests, formatting and Clippy. The separately invoked PyBoy comparison passed all 214 route steps. The installed-project harness explicitly ran the normally ignored Beacon Shift production and inspection parity test, including save migration. The browser world editor, animation, debugger, performance and recorded screenshot checks passed.
- Fresh pinned fixtures passed `verify-pocket-session`, `verify-pocket-inspect`, `verify-pocket-mcp` and `verify-pocket`. The full scripted Pocket suite verified 86 selected evidence files. The source and native package producers included both new starters and Studio sources.
- Security review led to run and engine checks, peer executable pins, expired-record cleanup and checked preview tool inputs. The follow-up found no concrete exploit within the trusted local account and Docker boundary. Architecture review led to immutable staging, nested-module fingerprints, command cancellation and close guards. The child-process test also checks that the recorded descendant PID is gone.
- Accessibility review led to keyboard grids, precise pixel descriptions, labeled comparisons, announcement and focus improvements. Source recheck found no further significant issue. VoiceOver and full keyboard access still need interactive verification. QA review led to crash and recovery tests, exact frame cases, failure comparisons, report validation, grouped collision editing and placed-object round trips.
- Early failures included stale fixtures, incompatible host and target compiler caches, missing Python packages and sandboxed IPC. Fresh fixtures, an isolated host target directory, Python 3.13 with the required libraries and local socket access resolved those failures. Private staging rejected a linked temporary directory and exposed Cargo's first-build package ordering. Tests now use owner-only storage and compare normalized lockfile records. An initial oversize test was optimized away. Preserving a valid tile slice reproduced the bank diagnostic.
- The desktop inspection service timed out twice with expired continuations. Launch Services and the running-application API confirmed startup. This does not establish full GUI acceptance. The local clock includes that wait. Active time is unknown. The execution skill was unavailable, so the repository workflow and SDLC fallback were used.

## Next verification

Run ordinary hosted CI on the proposed branch, the clean-profile native and accessibility exercises, and the opt-in live checks in an authorized account. Keep the existing paid Pocket job paused. Preserve local editing and ordinary Pocket play when inspection, preview isolation or live requests are unavailable. Keep prompts, images, saves, recordings and local build copies private. The [run record](run.json) retains reproducible commands, revisions and approved synthetic hashes.
