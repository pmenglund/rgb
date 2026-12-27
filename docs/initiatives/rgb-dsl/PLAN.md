# Make RGB game rules readable in Rust

| Review | Details |
| --- | --- |
| Status | accepted |
| Author | Codex |
| Created and updated | 2026-12-27 UTC |
| Accepted by | Martin Englund |
| Accepted on | 2026-12-27 UTC |
| Source | Standalone planning request of 2026-12-27. Keep Rust and make RGB a higher-level domain-specific language (DSL) for games written primarily by Codex. |
| Baseline | P23 at `767eb3a` · [Project intent](../../../INTENT.md) · [Planning evidence](../../journal/DSL00/PROGRESS.md) |

## What an author should be able to do

**Ask Codex to change a quest, review a few lines of game rules and replay the result.** Start with [Beacon Shift](../../../examples/pressure-plate-rom/templates/relay/README.md). The keeper grants the lens if lamps 1 and 2 are on. The Crown lift opens only when lamps 1, 2 and 6 are lit and all others are off. The author should be able to follow both rules without knowing object byte offsets, graphics timing or how to switch ROM banks.

The first playable milestone reproduces that quest unchanged. The second demonstrates a request the current editor cannot express on its own. **Play a special chime when the keeper actually grants the lens. Talking again should still show the dialogue and play the ordinary confirmation.** The game should need only a rule edit and a regression test.

Rust is the agreed direction. The API, opt-in starter and adoption tests below are proposals for review. This draft covers planning only.

### Proposed authoring experience

Use normal Rust functions, enums and small builders. The following illustrates the intended API for a conversation and a door. Names and signatures will be checked against the first working game.

```rust
fn talk(npc: Npc) -> Rule {
    on(Interact)
        .when(all_on(npc.requires()))
        .then(grant(npc.reward()).say(npc.greeting()).play(Confirm))
        .otherwise(say(npc.locked()).play(Denied))
}

fn use_door(door: Door) -> Rule {
    on(Interact)
        .when(all_on(door.required()).and(all_off(door.forbidden())))
        .then(enter(door.destination()).say(door.success()).play(Confirm))
        .otherwise(say(door.locked()).play(Denied))
}
```

For the second milestone, change the successful NPC branch to select `Chime` when the grant turns on `LENS`, otherwise `Confirm`. Bind `LENS` to lamp six in the game. Scope the reaction to the Lens room's keeper through the current interaction and room context. The name gives meaning to a lamp within this quest. Other rooms reuse that bit. Test repeat visits and reacquisition after a reset clears it.

## Design choices

| Responsibility | Owner and contract |
| --- | --- |
| World content | [Studio data](../../../examples/pressure-plate-rom/templates/relay/assets/studio.json) remains authoritative for placement, art, targets, requirements, rewards and text. [The host compiler](../../../tools/rom/src/studio.rs) validates it and produces the same three binaries. No duplicate quest file or schema change. |
| Behavior | A new game-local `src/rules.rs` defines triggers, predicates, actions and exceptions. The SDK provides the reusable vocabulary. Ordinary Rust handles custom mechanics such as sentry motion. Studio can edit a requirement without rewriting Rust. Opening and saving a world never requires running game code. |
| Execution | Add `rgb_game::rules` to the [allocation-free SDK](../../../crates/rgb-game/src/lib.rs). Compile the same small, deterministic functions for host tests and the SM83. Keep data in its mapped bank. Keep input, update order, saves, graphics and sound delivery in the game. |
| Feedback | Rust checks types and reports errors in the authored file. The asset validator reports the room, object, field and fix for invalid data. Replays check meaning and timing. Point failures back to authored rules or world fields. |

**Keep the first version small.** One interaction selects one branch from a snapshot. A branch can change flags, enter a room or end the game, with optional dialogue and one sound. Make incompatible state changes and duplicate effects unrepresentable or reject them before applying anything. Resolve the destination and dialogue before changing state. Apply the transition, then start the selected page and play the sound in the same update. An empty page means no dialogue. A failed condition can still show its locked message and play its own sound.

Use the existing page progression for multi-page sequences. Keep the current input precedence, one interaction per button edge, actor order and return points, including Start, Select, B, dialogue and enemy contact. Use the same gate predicate for drawing and activation. Avoid a heap, unbounded loops, recursive rule dispatch, queued callbacks and a second frame clock.

This keeps compiler errors and debugging in Rust. A separate parser, procedural macros and GBVM output would each add a second representation to maintain. Revisit those choices only after measuring a concrete limitation. The [GBVM benchmarks](../../GBVM-BENCHMARKS.md) compare interpreters and cannot predict the cost of these rules.

## Implementation order

Each task owns the indicated code, tests and a separate `docs/journal/<id>/` record. Use isolated task branches. Coordinate SDK, generator and Studio contracts with their owners before changing shared files. Keep the reviewed plan separate from execution progress.

### DSL01 · Establish the reference game

**Start from the integration revision.** Confirm the P23 banked relay, CLI and save migration paths. Check which Studio changes have landed. Generate an untouched `relay` game. Record tool versions, inputs, source and ROM hashes, production sizes, inspection fields, assertion frames, screenshots, scenario reports and disposable save fixtures. Before building the API, freeze the three tasks listed under DSL06 and their independent expectations.

At planning time the separate Studio branch at `7a41379` uses `fn drone(` for Swift navigation and changes the single `self.clock >> 4` in the relay timing test. Preserve those hooks and any added inspection fields. Its guards example owns `assets/guards.txt`. Coordinate any future change with that initiative. SDK work can proceed independently.

**Exit.** Reproduce [smoke](../../../examples/pressure-plate-rom/templates/relay/tests/smoke.json) and [the full route](../../../examples/pressure-plate-rom/templates/relay/tests/route.json) with both emulators. Deliberately break one gate in a disposable copy and show that the checks catch it. Record any baseline discrepancy before evaluating a candidate.

### DSL02 · Build the rule vocabulary and prove its semantics

**After DSL01.** The SDK owner adds `crates/rgb-game/src/rules.rs`, exports it from `lib.rs` and adds `tests/rules.rs`. Keep Rust 1.75 compatibility and the current dependency set. Use typed flag sets, page references, destinations, predicates and a fixed-size result. Prefer concrete types and constant constructors. Test the evaluator independently of the display. Keep relay record decoding and specific lamp names out of the SDK.

Update [starter copying](../../../crates/xtask/src/starter.rs), [native package inputs](../../../tools/native/distribution.txt) and [legacy package inputs](../../../tools/package-rgb.py) in the same change. All three enumerate SDK files. A missing module would break even a game that never calls it.

**Exit.** Check all 256 power values using an independent truth table. The keeper succeeds in 64 cases, sets lamp 6 (mask 32) even on repeat interactions and leaves unrelated lamps alone. The Crown door opens only at 35. Test empty requirements, forbidden lamps, invalid combinations, no partial changes and repeatable outcomes. In the Studio compiler, add room and object context to missing-target and contradictory-mask errors. Test the same errors through editor save and build. Compile examples that misuse a page as a destination and check that they fail at the authored line. Build existing standalone games offline.

### DSL03 · Play the same game through the DSL

**After DSL02.** The starter owner adds an opt-in `relay-rules` variant using the relay generator, bank selection, cartridge settings, assets, tests and references. Keep one copy of the world and goldens. Place only the variant-specific Rust and guidance under `examples/pressure-plate-rom/templates/relay-rules/`. Register the variant in the generator and add each new file to both package lists. Leave the original `relay` selectable and the default unchanged.

Adapt [the existing game loop](../../../examples/pressure-plate-rom/templates/relay/src/game.rs) to expose typed views of the eight ten-byte object slots. Resolve `give` as a reward, toggle or forbidden mask according to kind. Keep the three-byte header, 82-byte rooms, 33-byte pages and the stable save ID at room offset 11. Separate runtime room indices from saved IDs. Never persist an object slot or coordinate as identity. Borrow records only within the [mapped world](../../../examples/pressure-plate-rom/templates/relay/src/lib.rs).

Route NPCs and doors through authored rules first. Check the resource gate below before extending them to switches, pickups and the beacon. Keep movement and collision in Rust. Share the existing game loop where practical and avoid adding runtime switches to the reference game.

**Exit.** The world produces identical tile, cell and object bytes. Extend [the route test](../../../tools/studio/src/lib.rs) to compare reference and candidate traces at the same input ticks, in addition to comparing emulators. Record the first difference. Include simultaneous input and collision on an interaction tick. Require the same fields, pictures and transition timing at the recorded checkpoints. The keeper takes power from 3 to 35, shows two pages and admits the player to room 9. Check denial, holding A, skipping dialogue, reset, collision, win and restart. Preserve v1 and v2 saves, including reorder, blocked spawn, previous slot and explicit Select to upgrade. Different native code may change the ROM hash.

### DSL04 · Prove that a new rule is easy to author

**After DSL03.** In a separate example change, use the pre-grant and resulting flags to choose the special chime. Use the stable Lens room ID and the NPC grant event. No new save bit is needed. Include a short recipe in the starter guide showing the edit, a custom Rust hook and a failing example. Keep the unmodified parity example available.

**Exit.** Compile the same game rules in a host harness. Extend the [SDK test port pattern](../../../crates/rgb-game/tests/sdk.rs) to log every `GameIo::pulse` with its update number and assert values, count and order. The [replay runner](../../../tools/native/src/scenario.rs) discards audio. Exercise a failed attempt, first grant, held button, repeat conversation, restored lens, reset and new grant. Require one sound per accepted interaction and no change to unrelated rooms, visuals or saves.

Prove reuse outside the lighthouse with a host test for a chest linked to guards A, B and C. Defeats A, B, D, C, C produce locked, locked, locked, open, open and one unlock sound. Exercise a changed group and keep an empty group locked. If the Studio guards starter is available, also rerun its original scenario. Keep the host test independent of that branch.

### DSL05 · Verify editing, installation and rollback

**After DSL03, with DSL04 examples included before sign-off.** The tooling owner exercises [editor saves](../../../tools/native/src/studio.rs), [development rebuilds](../../../tools/native/src/launch.rs), [installed game checks](../../../tools/test_studio.py) and [clean installations](../../../.github/scripts/clean_install.py). Extend the install matrix explicitly for the new starter. Keep the existing relay variable and paths bound to the reference when later tests use them.

**Exit.** Change a lamp requirement and a line of dialogue in Studio, reopen and rebuild. Only authored data changes. Change a Rust reaction and verify the world stays untouched. Detect stale saves, bad links, invalid text, compiler errors and a bank overflow without replacing the last playable build. Restore valid input and confirm one working rebuild. Verify relocated builds, editor, debug, record, test and local export on macOS and Linux. Run the existing Studio source-link and patrol checks when present.

No in-place migration. Old projects keep their vendored SDK, compiler, launchers, save format and content. To roll back, withdraw the new generator option and its packaging together. Keep released projects buildable from their matching sources. Preserve user edits and saves. Do not silently change existing templates.

### DSL06 · Decide whether to expand

**After DSL04 and DSL05.** Compare Codex on fresh copies of ordinary relay and the equivalent rules variant. Use the same model, effort, tools, setup, task descriptions and held-out tests. Alternate which variant runs first. Include the chime change, a compound door condition with different feedback on denial, and diagnosis of an invalid room link. Exclude worked solutions from the task context. Score each run against the same intended behavior.

Record first-pass correctness, repair attempts, files touched outside the intended change, elapsed time and available token counts. Mark missing measurements as unknown. Report repeat runs and failures individually. Keep private prompts and credentials out of the journal. Offline checks can establish correctness. Claims about Codex productivity require observed runs.

**Exit.** All cases pass without hand-editing generated binaries or changing goldens, SDK internals or unrelated behavior. Recommend wider use only if at least two of the three tasks take fewer repairs or touch fewer unrelated files, with no regression on those measures in the third. A tie or insufficient evidence leaves the DSL opt-in. Report the small sample and separate feature implementation cost from the one-time SDK investment.

If adoption is justified, use a second game to decide which behavior deserves a reusable API next. Prioritize a bounded `Say → Wait → Move` sequence or patrol behavior when repeated handwritten state machines are the measured problem. A richer editor format would need stable object IDs and a separate compatibility decision.

## How to verify the work

These are **planned checks** from the repository root. [DSL00](../../journal/DSL00/run.json) lists the smaller checks actually run while planning. Use the [supported toolchains](../../../docs/SOURCE_INSTALL.md), cached locked Cargo inputs, a native linker, loopback for the editor, SDL2 for Linux tests, Xcode for Mac integration and the pinned PyBoy setup. Foundation needs its pinned upstream inputs. Clean-install jobs acquire dependencies in a fresh home before testing offline.

```sh
set -eu
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo test --workspace --locked --offline
cargo xtask verify
for project in tools/rom tools/studio tools/native
do
    (
        cd "$project"
        cargo fmt --check
        cargo clippy --all-targets --locked --offline -- -D warnings
        cargo test --locked --offline
    )
done
```

Use fresh destinations. Run only the reference in DSL01. The second template becomes available in DSL03. Give both games the same package name so the header is comparable. The final Studio exercise edits the disposable project, so retain comparison evidence before it runs.

```sh
set -eu
rgb="$PWD/tools/rgb"
"$rgb" setup --pyboy
"$rgb" doctor --json --pyboy
work=$(mktemp -d)
for template in relay relay-rules
do
    "$rgb" new --template "$template" --name beacon "$work/$template"
    (
        cd "$work/$template"
        "$rgb" build
        "$rgb" test --compare
        "$rgb" stats --scenario tests/route.json --json
        "$rgb" stats --frames 300 --json
        "$rgb" export
    )
done
for asset in tiles cells objects
do
    cmp "$work/relay/assets/$asset.bin" "$work/relay-rules/assets/$asset.bin"
done
python3.13 -B tools/test_studio.py "$work/relay" tools/rgb
python3.13 -B tools/test_studio.py "$work/relay-rules" tools/rgb
"$rgb" package --source "$work/dist"
python3.13 -IB .github/scripts/clean_install.py "$work/dist/rgb-source.tar.gz"
```

**Resource gate.** Apply [the existing relay limits](../../../.github/scripts/clean_install.py) as `budgets.json` in both clean-install cases. Only `rgb test` enforces them. Keep the 65,536-byte cartridge, 2,982 route ticks over ten rooms and the 14,835-byte full-world fixture with page 128 accessible. Require the 16 KiB bank checks and compare production against production and inspected against inspected.

| Inspected route measurement | [P23 observation](../../journal/P23/run.json) | Existing maximum |
| --- | ---: | ---: |
| Fixed ROM extent in bytes | 8,110 | 11,000 |
| Static work RAM in bytes | 34 | 64 |
| Sprites visible / competing per line | 3 / 2 | 3 / 2 |
| Longest picture interval in CPU cycles | 1,014,024 | 1,050,000 |
| Ticks without a completed picture | 226 | 230 |

Only four missed ticks separate the historical result from its cap. Measure the first two rules in an emulated SM83 build early. If a generic chain grows code or adds missed pictures, inspect the SM83 output and simplify the evaluator before expanding. Record sampled stack pointers separately. A sample cannot prove a worst-case bound.

**Integration.** Require independent review, Foundation, Native RGB and RGB Pocket CI on the combined revision. Preserve failing inputs, first differing state or image, ROM hashes and platform-specific reports. A regression blocks promotion. Do not weaken limits or replace the reference. Report unavailable checks separately. Physical hardware, cartridge writes, publication and a change of default are outside this draft.

**Decision for review.** Start with the opt-in Rust API, keep world data in Studio and use the two playable milestones plus the authoring comparison to decide whether to expand. The main uncertainty is whether the abstraction saves enough editing and debugging work within the measured cartridge budget.
