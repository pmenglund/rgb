# Build RGB Studio for macOS

| Review | Details |
| --- | --- |
| Status | accepted |
| Author | Codex |
| Created and updated | 2026-12-27 UTC |
| Accepted by | Martin Englund |
| Accepted on | 2026-12-27 UTC |
| Sources | [Intent](INTENT.md) accepted at `2d97c86` and [specification](SPEC.md) accepted at `249f206` by Martin Englund on 2026-12-27 UTC |

## What the author can try first

**Pause RGB Pocket, select the door and ask “Why are the bars still there?”** The author sees which frame, picture, values and lines of Rust will be shared. They resume play. The answer still points to that moment. In one build the passage is clear. In the other the latch opened but the screen still shows bars. This is the first working milestone, before a full level editor.

| Milestone | What to demonstrate | Work |
| --- | --- | --- |
| Ask in Pocket | Pick the door by mouse or keyboard. Ask the same question about two unlabeled runs. Check the answer against each picture and its exact source. | GE03–GE05 |
| Follow and try a fix | Open that door in the native Swift editor, review a Rust change and compare the crossing in a separate run. | GE06–GE08 |
| Make a game edit | Move one sentry by hand, undo, then request the same move from Codex. Edit a shared frame, a Rust rule and a patch of a PNG. | GE09 |
| Build a room | Connect guards to a chest, paint connected walls, animate a walk and locate a crowded scanline. | GE10–GE12 |
| Verify the whole workflow | Repeat the demonstration and eight editing checks from a clean installation. Report offline, Mac and live results separately. | GE13 |

This draft proposes the implementation order and technical choices. Execution requires separate authorization. The [GE02 journal](../../journal/GE02/PROGRESS.md) records planning evidence. No implementation milestone has passed.

## Starting point and decisions for review

The accepted documents are on a branch based on `5903b1a`. The newer code inspected at `767eb3a` includes P22's native CLI and P23's banked relay and pixel editing changes. The integration owner should start GE03 from a revision containing both sets of work. Check the actual merge base, rerun the examples and verify both reviewed files before relying on the plan.

```text
2e849e77dcaba5d78243872ff4e8d39e4ac637b0f38584897789c41f711df8af  docs/initiatives/rgb-studio/INTENT.md
54d98575d5fd5112ed9c29ac2440fec8181966d3a32604adb24de75435c70334  docs/initiatives/rgb-studio/SPEC.md
```

**Two Mac apps, one selection.** Keep [Pocket](../../../apps/RGBPocket/README.md) responsible for play and session control. Add `apps/RGBStudio` as a SwiftUI/AppKit app and a shared Swift package under `apps/` for the inspector, selection UI and context review. Keep the Rust SDK, CLI, browser tools and launchers working. Reuse the [existing host crate](../../../tools/studio/Cargo.toml) for data-only selection and validation code. Extract pure operations from `tools/native/src/` where needed. Expose a small versioned, bounded request/response interface through an installed Rust helper. Invoke it directly from Swift, without starting a web server or loading project extensions.

**How records stay linked.** Use immutable IDs and the same field definitions in Rust, Swift and test fixtures. Agree on changes to the session, editor and build contracts with their owners before parallel work.

| Record | Created by | Meaning and lifetime |
| --- | --- | --- |
| Source and draft revisions | Studio document owner or fixture builder | Identify saved source by project and a digest of the exact relative inputs and their hashes. A draft names its base, a new epoch on open, an edit counter and content hashes for every affected document and dependency. |
| Build receipt and selection manifest | Trusted build tooling | The manifest names its source revision, ROM and descriptor digests. It maps targets to fields, geometry, usages and source references without granting file access. The receipt binds their hashes, actual inputs, template and toolchain. |
| Captured selection | Pocket observer | Bind a capture ID to the receipt, session, run, frame, cycle, game update, picture, published values and chosen instance lifetime. A capture can outlive play. It conveys no session authority. |
| Request and proposal | Shared inspector and Studio | Each request names the capture or draft, targets, reviewed context and allowed changes. Questions have an empty write set. Each proposal names the request, exact base draft and validated diff. A question cannot become a proposal without new review. |
| Candidate and comparison | Preview runner | The candidate receipt names the proposal or manual draft and tested content. Each comparison names both receipts, the original run, the new run and verified starting conditions and input log. |

Reject missing or mismatched references at every boundary. Test a restart with reused counters, a rebuilt ROM, a changed dependency and a later selection. None may inherit an earlier request, link or test result. Keep the last tested revision visible.

**What persists.** Keep personal zoom and window state in Application Support. Propose a versioned project file under `.rgb-studio/` for shared brushes, layer locks and editor-only settings, created on explicit Save and included in conflict checks and undo. Put gameplay properties, events, collision data and animation timing in the example templates' authored files consumed by ordinary CLI builds. Prove a CLI build works with editor settings absent. Keep derived picking data outside authored files. Never silently change the relay schema or target generated binaries.

**Private copies.** Copy only authorized build inputs or files in the current save transaction. Keep snapshots, handoff data and recovery records in private app-owned storage outside project trees, packages, CI artifacts and publications. Expire handoffs after use or timeout. Purge unpinned snapshots when their last capture or draft closes, on cancellation or project removal. Offer explicit local retention and deletion of pinned builds. Remove recovery copies only after verified commit or rollback. Flag unresolved recovery even if the project is removed.

**Feasibility checks.** Start small synthetic probes for the three risks below in GE03. Their owning tasks must demonstrate the safeguards before enabling the corresponding feature. If a probe fails, keep that feature unavailable, record the gap and continue independent offline work. Revisit any change to accepted behavior with the owner.

| Decision | Proposed approach | Evidence needed |
| --- | --- | --- |
| How to contact Codex · GE05 | Evaluate a pinned Codex App Server adapter in a dedicated broker. Start each request with a fresh context. Separate authentication from model-visible data. | Prove the effective request includes only reviewed game context, with no ambient project instructions, tools, shell, memory, connectors or Pocket access. Validate destination and retention disclosures. A read-only working directory alone is insufficient. |
| How to save several files · GE07 | Stage on the same volume, coordinate access and keep a private recovery record and originals until all replacements are verified. | Prove preservation under replacement races, failed writes and interruption. Refuse unsafe destinations before writing. Independent file renames alone cannot satisfy the requirement. |
| How to run a candidate · GE08 | Evaluate a disposable offline VM with a pinned compiler image and dependency cache. Copy in only declared inputs. No host mounts, host credentials, network or device passthrough. | Prove host support, distribution rights, startup cost and parent/child containment on a supported Mac. A temporary checkout alone provides no isolation. |

## Implementation steps

Each task owns the paths indicated, its tests and a separate `docs/journal/<id>/` record. Use isolated `task/<id>-<slug>` worktrees. Coordinate shared paths through the integration owner. The main offline path is GE03 → GE04 → GE06 → GE07 → GE09. GE05 adds conversations after GE04. GE08 adds isolated trials after GE07. Only the corresponding integration checks wait for those features. GE13 still requires the full set of results.

### GE03 · Bind a built game to its source

**Depends on the combined baseline.** The build and SDK owners extend [inspection preparation](../../../tools/pocket/build-inspection.py), [input tracking](../../../tools/pocket/inspection_inputs.py) and `tools/studio`. Establish the shared Swift package now. Round-trip selection, context, proposal and error examples through Swift and Rust before wiring either app. Save an immutable source snapshot for each build after any test mutation and before temporary files vanish. The faulty build replaces a conditional tile count with a constant two. Resolving both builds against checkout HEAD would hide the cause. Store the receipts and snapshots separately from the strictly checked Pocket fixture directory. Create a separate editable project only on request. Never edit a retained snapshot.

Define a versioned, declarative template mapping for rooms, layers, draw order, placement versus definition, field names, bounds, lifetime, typed properties, references, events and checks. Start with `door.open`, the rectangle at (72, 64) of size 8 × 8, `DOOR`, `Room::ground` and the display write. Accept fixed bounds or explicit transforms of same-frame coordinates. Resolve only within independently authorized project inputs or installed SDK files. Reject absolute paths, traversal and linked components before reading. Check identity and hash on the opened file before displaying or attaching any excerpt.

**Exit · R6.** Verify moved, overlapping and reused-slot examples, stale digests, unknown versions and corrupt mappings. Keep flat and named inspection working. Check release ROM byte parity, absent inspection symbols and fixed, allocation-free inspected storage. Verify private permissions and cleanup on close, cancellation and project removal, including retained and released builds. An unverified selection can yield a region question or a fresh manual source selection, never an inferred edit target.

### GE04 · Select the exact object in Pocket

**Depends on GE03.** The Pocket owner extends [session snapshots](../../../pocket/session/src/snapshot.rs), history and [the C bridge](../../../pocket/ffi/src/lib.rs). The current image copy supplies pixels and a frame number. Add a bounded observer operation returning the allowed fields and pixels from one retained capture. Use the existing session worker and Swift owner queue. Copy before releasing the pin, bound outstanding captures, and keep file I/O and chat off the emulation path. Export an allowlist of values. Exclude CPU state, raw memory, invitations, saves and starting-save digests.

In [Handheld.swift](../../../apps/RGBPocket/RGBPocket/Handheld.swift), invert the actual LCD transform into 160 × 144 pixels. Outline only in pause or history. Place the inspector in a native panel beside the game. Show the selected door's name, room, open flag and links to the verified rule and display code. Offer the same ordered overlap choices, accessible names, room and state by keyboard. Trace a moving instance alongside collision bounds, walls and relevant inputs. Stop at gaps, despawn or slot reuse. Publish missing positions and lifetime data in an inspected fixture and prove alignment with displayed frames.

**Exit · R1, R6.** Verify the outline at tile (9, 8). Check both inside corners, adjacent pixels and bezel at two sizes and 1×/2× scale. Cover background and multi-sprite objects, crossing actors, missing metadata and expired history. Inspecting history leaves play alone. Deny observer attempts to pause, inject input, take control, read saves or write memory. Compare a run with and without the observer under identical inputs.

### GE05 · Ask from a paused frame

**Depends on GE04.** The shared Swift UI and broker owners implement **Ask Codex** in Pocket. Show the destination, retention, instruction, exact text, image, fields, optional input slice and scope. Allow removal and narrowing before Send. Treat game text as data. Use request-local attachment IDs for citations. Verify them locally before offering links. Never accept a returned path or command. Disconnect preserves the local draft without auto-send. Handle timeouts and discard cancelled, late and malformed results. Never queue an automatic retry.

**Exit · R2, R7.** Run the same question blind on both builds. Withhold role names, expected values, reference pictures and diagnostic filenames. Resume and switch targets during the request. Restart, evict history and release pins. Submitted evidence remains fixed and a new unavailable capture is reported. Score the frame, open latch, visible result and source-supported cause separately. A clear door must not be diagnosed as faulty. Repeat with a region only and with source withheld.

Use a scripted responder first. Put unique synthetic markers in excluded credentials, saves, invitations, unselected inputs, prior turns and cancelled replies. Check outbound payloads, subsequent contexts, logs and exports for leakage. Include a game string requesting extra access. Simulate disconnect and timeout, then reconnect. Compare the retained draft byte for byte and count zero additional sends until a fresh Send. Inspect that request for prior and late markers. Record a separate authorized live result for both blind questions. The first milestone stays partially verified until those pass.

### GE06 · Open the captured door in Studio

**Depends on GE03 and GE04.** The Mac app owner adds the Studio Xcode project, window routing, shared inspector and a minimal Rust editor. Support File → Open and **Open in RGB Studio** without Codex. Use a short-lived, single-use local handoff bound to the two verified apps and user. Transfer a frozen selection and opaque project identifier. Resolve the root from Studio's own grants or a native folder choice. Recheck the build and source independently. After GE05, verify an answer link takes the same route.

**Exit · R3, R5, R6.** With two dirty projects, test cold launch and focus of an open window. Verify the picture, door, fields, matching Rust and preserved zoom, focus and drafts. Pocket stays paused. Reject forged, replayed, expired and foreign handoffs. A changed source shows the captured revision, a comparison and a rebuild option. A standalone ROM supplies no editable project. Opening never executes code, installs tools or migrates files.

### GE07 · Make direct and proposed edits use the same operations

**Depends on GE06.** The document and Rust helper owners implement typed edits for properties, cells, decoded pixel regions and revision-bound Rust ranges. Begin with the door write and Intake placement. Use recorded proposals offline and connect the GE05 adapter when available. Parse responses as untrusted data. Recompute all effects locally, including dependent uses, locked layers and unchanged files. Run the same validators for manual edits. Review a semantic preview beside the source diff. To expand scope, preserve the instruction, list additional reads and edits and require fresh approval before sharing or proposing them.

Apply all validated operations to the open documents as one undo group. Recheck revisions, dependencies and target identities first. Hand changes invalidate prior previews and test results. Try is optional. Discard does nothing. Undo preserves unrelated edits and Redo rechecks preconditions. On explicit ⌘S, use the following recovery protocol.

1. Coordinate access and recheck root, target identities and contents. Stage same-volume replacements. Persist the transaction ID, file identities, before and after hashes, private originals and draft versions. Flush the journal, staged files and their directories before the first replacement.
2. Journal each intended replacement, revalidate the expected version, replace and verify it, then flush the directory and record completion durably. Commit only after verifying the entire set. Reject configurations that cannot protect competing writes.
3. Before reopening for edits, reconcile the journal and actual file versions. Roll back uncommitted writes only where the current version belongs to that transaction. Verify committed versions before cleanup. Repeated recovery must be safe. Preserve drafts and private copies on ambiguity and never overwrite a competing writer.

**Exit · R7, R8.** Exercise mixed valid and invalid edits, an extra pixel, a hidden test change, shared rule changes, reordered objects, concurrent writes, swapped links and a second-file failure. Crash before and after each durable transition, including between two replacements. Restart twice and verify recovery. Check private permissions, exclusion from exports and cleanup after success, cancellation, project removal and recovery. Compare every prior file and draft, including unrelated changes. Treat partial saves or lost external edits as blockers. Review, Apply and Undo must also work with Codex disconnected.

### GE08 · Try the repair without changing the original

**Depends on GE07.** The preview and Pocket owners implement **Try** as an explicit action. Stage the reviewed draft in a fresh guest, bound resource use, validate returned sizes, formats and identities, and destroy the guest on completion or cancellation. Probe both a build and its child with a dummy credential, test listener, mock device and external sentinel. Require denials and unchanged originals. If isolation fails preflight, start no candidate process. Keep authentication and all live save data outside the builder.

Verify the original with [strict replay](../../../pocket/session/src/replay.rs). Use a separate machine for the changed ROM and descriptor. Match engine revision, hardware, startup, reset and complete cycle-stamped inputs. For save-backed games, the owner explicitly supplies a private initial copy through the trusted replay flow. Verify it locally and use disposable copies. Never substitute a blank save. Compare each run's first observed closed-to-open transition, player, switch, door pixels, time shift and subsequent crossing. Missing prerequisites make comparison unavailable. A reproduced failure to open, clear or cross fails the test.

Offer a new, explicitly named regression after reviewing its assertions. Store a cycle-based Pocket scenario with a dedicated local runner. The [native scenario runner](../../../tools/native/src/scenario.rs) expects a flat descriptor and post-boot ticks. Do not silently convert the named capture or replace any approved oracle.

**Exit · R4, R8.** Compare the failed and repaired views side by side. Use frame 15 closed and frame 16 open at update 14, player (7, 9), as [reference evidence](../../journal/RP04/PROGRESS.md) only. Compare the 8 × 8 doorway against the independently reviewed images and verify unaffected pixels. Include a shifted transition, a failed candidate, missing inputs and an incompatible initial save. Verify the original session, save, recording, fixture and working tree remain intact. Repeat the complete first demonstration with overlap, absent metadata and mismatched builds.

### GE09 · Create, edit and play real projects

**Depends on GE06 and GE07.** The Studio and CLI owners finish Finder launch, New from installed templates, Open, sidebar, room and sprite canvases, Rust editing, menus, keyboard shortcuts, focus, dirty state and diagnostics. Surface Inspect, Edit, Ask Codex, Find usages, Preview, Test and Undo where applicable. Explain disabled actions. Discover the managed CLI or a chosen compatible installation without shell configuration. Use its project and toolchain checks. Offer setup, cancel and recheck in the app.

Play and Test use explicitly trusted saved projects. Offer Save or Cancel for pending edits. A failed build preserves the last playable run. Show the launched build identity and preserve drafts on return. Reuse [room handling](../../../tools/native/src/rooms.rs), [relay editing](../../../tools/native/src/studio.rs) and [world validation](../../../tools/rom/src/studio.rs). Preserve independent map and PNG revisions, v1 ordinal rooms and v2 permanent room IDs, retired IDs, `next_id`, bank limits and existing saves. An object index still expires on reorder. Keep the eight-object limit.

**Exit · R5, R6, R9.** Check a clean Mac profile, missing tools, cancelled setup and successful retry. Disable both Codex and Try. Create a single-room game, edit terrain, a sprite and Rust, save, reopen, undo a new edit, run Test and compare Play with `rgb dev`. Exercise the four cases below using the real inspector, manual edits and scripted responses. Repeat the scoped move live after GE05 and isolated comparisons after GE08.

| Selection | Required evidence |
| --- | --- |
| Intake placement | Manual and proposed moves produce only `/rooms/1/objects/4/x` 7 → 8 in the reviewed fixture. Show patrol 7–9 → 8–10. Switch to Turbine while waiting. Verify both rooms, the route and undo. Explain the wall at (16, 11) for column 14. Reject stale indices. |
| Shared art | Decline extra scope for a blink. Select frame 36, list fourteen uses in nine rooms and preview animation with frame 37. Reject and compare every pixel. |
| Shared rule | Explain the clock without edits. Change `Room::drone` from 16 to 32 ticks per step. Check positions and collisions in uninterrupted play, with identical map and art. Add inspected-only position, clock and lifetime observations where current relay fields fall short. |
| Player PNG | Confine a badge to the selected rectangle in `assets/player.png`. Compare decoded pixels outside it, rebuild from the CLI and check the result in play. |

### GE10 · Connect reusable objects and events

**Depends on GE09.** The template and inspector owners add a separate redistributable guards-and-chest project. Expose typed ranges, inheritance, reset, mixed values, pinning, callers and creation, update, collision and interaction handlers. Show roles, dependencies and the entire proposed change across files. Request additional scope for a missing event or sound.

**Exit · R10.** Reopen after changing the default from 2 to 4 with A overridden to 3. Verify `[3,4,4,4]`, then reset to all fours. Select A, B, C and the chest. Defeat A, B, D, C. Only C unlocks the chest. Count one sound event despite a repeated notification and another update. Undo and replay the original behavior.

### GE11 · Paint layers and animate sprites

**Depends on GE09.** The canvas and template owners add a separate layered-room project. Support terrain, collision, actors, triggers, room links and paths. Make visibility editor-only and enforce locks across individual, grouped and proposed changes. Preview all auto-tiled neighbors before committing a stroke. Add persistent brushes, pixel tools, frame stepping, onion skinning and tick duration editing.

**Exit · R11.** Stamp the same L brush into two empty 3 × 3 patches. Verify north/east connectivity, remove the east neighbor and check the north end. Compare the preview's complete cell list, including neighbors outside the stroke, with the saved diff. Check tile IDs and locked collision bytes through direct, grouped and proposed edits, one-step undo and reopen. Save and reopen actors, triggers and room links. Inspect the path and play through it. Hiding a layer must leave the game trace unchanged. Compare exports with guides on and off. Verify frame order and timing after reopening and in play. For GE10 and GE11, retain versioned inputs, exact changes, unchanged hashes, input sequences and independently reviewed traces. Run the saved CLI builds against the same expectations.

### GE12 · Attribute cartridge costs to the selection

**Depends on GE09.** The measurement owner extends [budget sampling](../../../tools/studio/src/lib.rs) and native scenario reporting. Join measurements to known contributors via the manifest. Label estimates, compiler limits and samples separately. Include template, build, inspection mode, route, frame interval and display-off gaps. Show ROM and bank space, static RAM, observed stack, tile and sprite use, palette limits, timing and scanline pressure. Unknowns stay visible. Compare equivalent builds only and offer headroom as optional reviewed context.

**Exit · R12.** Pin a small scene, route and independently checked build report and frame trace. Compare selected contributors, values, units and labels for every metric above, including static RAM, observed stack, tile counts, total sprites and timing. Remove an observation and require “unknown”. After GE08, compare matched before/after runs and refuse a delta for a different route or inspection mode. Verify optional context can be removed. In a dedicated crowd fixture, drive one line from ten sprites to eleven and back. Identify the line and contributors, then clear the warning. Link an illegal palette and over-limit ROM to the responsible asset or diagnostic. A sampled peak makes no worst-case claim.

### GE13 · Verify the installed workflow

**Depends on GE03–GE12.** The integration owner updates packaging, [distribution inputs](../../../tools/native/distribution.txt), installation checks and required CI jobs. Test an installation outside the checkout. Preserve old launchers, CLI and browser workflows, saves and Pocket replay. Run independent security, concurrency, accessibility and QA reviews and repeat affected checks on the merged tree. Keep untrusted builds off privileged runners. No flashing, publishing or paid workflow changes are part of this plan.

**Exit · R1–R12.** Record one result per requirement and per demonstration below. Resolve failures and rerun affected checks. A scripted pass cannot close a live check. Do not declare completion while required evidence is missing.

## Verification and recovery

| Accepted outcome | Requirements | Evidence owners |
| --- | --- | --- |
| First demonstration | R1–R4, R6–R8 | GE03–GE08, both door builds and a separate repair |
| Editing check 1 | R5–R6 | GE06, GE07, GE09, Finder and CLI parity |
| Editing checks 2–4 | R6–R9 | GE07–GE09, placement, shared art, validation and stale targets |
| Editing checks 5–6 | R7–R9 | GE07–GE09, Rust timing and bounded PNG |
| Editing check 7 | R8, R10 | GE07, GE10, grouped changes and event trace |
| Editing check 8 | R11–R12 | GE11, GE12, tile, animation and crowd traces |

**Existing checks.** Run these from the root with the [pinned Pocket prerequisites](../../../compatibility/rgb-pocket/README.md). For fresh cartridges run `sh tools/pocket/build-fixtures.sh /absolute/new-build` in the SM83 shell first. In the host shell set `RGB_POCKET_FIXTURES` to its `fixtures` directory. Use locked dependencies, the documented Python environment and SDL2 with loopback for native tests.

```sh
shasum -a 256 docs/initiatives/rgb-studio/INTENT.md docs/initiatives/rgb-studio/SPEC.md
python3 -B tools/test-inspection-contract.py
cargo test --locked --offline --manifest-path tools/rom/Cargo.toml --lib studio::
cargo xtask verify-pocket-session verify-pocket-inspect verify-pocket-mcp
cargo xtask verify-pocket
(cd tools/native && cargo fmt --check && cargo clippy --all-targets --locked --offline -- -D warnings && cargo test --locked --offline)
```

On a graphical Mac, run the [existing Pocket checks](../../../apps/RGBPocket/README.md#verification). In a disposable installed relay project run `rgb test tests/route.json` and `rgb stats --scenario tests/route.json --json`. In each supported starter run `rgb build` and compare `rgb dev` with Studio's saved build. Retain separate production and inspection results.

**New checks to deliver.** Add deterministic fixtures with each step. Provide `cargo xtask verify-studio` for offline contracts and scripted scenarios, a shared RGBStudio Xcode test scheme, clean-profile Finder exercises, containment and recovery tests on a trusted Mac, and a separate opt-in live harness. Verify ordinary CI with no credentials. Extend required jobs and keep merge policy, release checks and evidence validation aligned. Run two blind door questions and one scoped Intake move with real Codex only in an authorized test environment. Independently score observed facts and exact changes. Keep [Pocket's paid check](../rgb-pocket/PLAN.md) paused.

Follow the [status conventions](../../COMPATIBILITY.md). Record fixture versions, build hashes, tool versions, expected and observed results, commands and approved evidence links. Separate offline, Mac, live, emulator and hardware results. Keep unrun live cases pending. Record blockers and the next action. Follow [licensing](../../LICENSING.md) and [publication](../../PUBLICATION.md) rules. Keep private inputs, prompts, replies, images, saves and replays out of shared artifacts. Use synthetic fixtures and approved summaries.

If a boundary fails, disable its entry point and preserve local editing, existing launchers and unmodified source. Disable untrusted mappings independently of ordinary Pocket play. Preserve failed-save recovery data until reconciled. Recheck source hashes, affected dependencies, compatibility and independent reviews before restoring a feature.
