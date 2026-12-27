# RGB Studio and the Rust rules starter

Started 2026-12-27 08:55:54 UTC after the DSL turn completed. Isolated branch `task/GE17-studio-rules` starts at `a6f227f4fcf8f95f1229e84e329caeae357d1e88` and incorporates the completed DSL work at `2394fd3579021abc0f09eddeb521c1af46ba651a`. The [Studio plan](../../initiatives/rgb-studio/PLAN.md) and [DSL plan](../../initiatives/rgb-dsl/PLAN.md) stay unchanged.

Support New Game, Open, editing and saving Rust rules, validated object requirements and dialogue, rule-aware questions and reviewed edits, and Pocket source navigation from an inspected build. Keep existing starters and game behavior. Hypothesis: the same game-local rule file can serve native editing and the existing reviewed scope, while the host world compiler remains the authority on proposed object changes. Verify on macOS with the installed kit, isolated staging, host behavior tests and emulated play. No live model requests.

Merged the two input trees in the integration worktree only. Reconciled the clean-install matrix and both distribution manifests, retaining guards, layers, both relay variants, their SDK and host fixtures.

## Implemented

The [Studio guide](../../../apps/RGBStudio/README.md#edit-a-rust-interaction) describes the two scopes. The new starter is explicit. Existing Relay projects keep their original behavior. The game supplies typed Rust compiled ahead of time. No interpreter runs when a project opens.

The Rooms inspector edits a single object's five fields through the existing world compiler. Codex replies use a captured project, revision, room and slot. Changes to Rust use a named, bounded function selection and clear build trust on application. Both paths keep review, draft, save, undo and conflict detection. The paused inspector offers the captured rule functions for the chosen placement. Requests from Studio attach that frame and published state only when the saved inputs still match.

## Verification and review

- Built and ran both Relay variants at the same game name. Authored assets compiled to identical bytes. The comparison runner matched game state, production and inspection pictures, frame counts and final saves over 2,982 route ticks, 422 smoke ticks and 278 contact ticks. It also verified that contact reached a sentry.
- Verified the three host checks before and after the example Lens chime edit, including repeat interaction and stable room identity. Replayed the edited cartridge route. The installed CLI created all eight starters. A disposable clean home exercised missing tools, cancellation, offline retry, doctor and a game test.
- The Swift test built a real inspection cartridge and supplied a controlled paused observation of the Lens keeper. It checked current room filtering, power, function excerpts, handoff, stale drafts, mismatched captures and source tampering. Separate two-process handoff and Play/dev checks used disposable native peers. No new Codex calls.
- Independent security review reported no actionable findings. Independent QA identified missing direct UI and hosted coverage. Reused the clean macOS install's inspected cartridge in a targeted Xcode gate that requires one passing test and zero skipped. The isolated test edits a private copy only. The local kit variant also rebuilds and replays the saved lamp change. Added all five role labels to the tests.
- A disposable macOS accessibility driver linked the Studio sources and bundled author helper with an isolated home. The initial native menu was difficult to locate via accessibility. Replaced it with three labeled actions. The final run verified all three scopes, pressed Edit This Object, turned off required lamp 2 on the keeper at (13, 9), opened Review Changes, confirmed the draft stayed unchanged until Apply, saved, reopened with need=1, undid, saved and followed rules::interaction to Test Route. No game outside the fixture was edited. An early temporary home under /tmp triggered the no-links save guard. Retrying in an owner-only temporary Applications directory passed without changing the guard.

## Reproduction

Run cargo xtask verify-studio on macOS with the target CLI and door inputs described in the Studio guide. Set TEST_RUNNER_STUDIO_DEMO_DIR to the local target fixture directory for the isolated comparison. To check behavior parity, generate relay and relay-rules with the same game name, run rgb build and rgb test in each, then run the following commands with absolute paths.

```sh
RGB_RELAY_TEST="$PLAIN" RGB_RULES_TEST="$RULES" cargo test --release --locked --offline --manifest-path tools/studio/Cargo.toml --lib route::rule_parity -- --exact --ignored --nocapture
python3 -B tools/studio/play_parity.py "$PAIR" --template relay-rules
python3 -B tools/studio/check_pair.py "$RGB_STUDIO_DOORS"
```

To repeat the UI exercise, choose the Lens keeper in Rooms, verify that the three Ask Codex buttons distinguish a single placement from each shared function, and perform the edit and undo above. With Play & Inspect, use Pocket’s pause and frame inspector, select the keeper, and follow its interaction link. The separately measured live Codex checks from GE16 did not use this new DSL context.

## Delivery

Implementation `fd8931812cc4` passed the final local checks. Independent QA rechecked both repairs with no outstanding material findings. The [run record](run.json) includes timings, tests, hashes, reruns and limitations. The native and legacy source packages both contain the expected DSL sources. The native archive also contains the Swift editor and its tests.

Updated the local development pair as one unit. The previous GE16 files are retained in the owner's application support directory. The running GE13 process was left alone. Reopen the development app to pick up the new version. The installed CLI passed both targeted Studio tests and no command override was set.

This branch is local. No publishing authorization was assumed for the DSL commits. Main and draft PR 18 are unchanged. Hosted CI remains a pre-integration check on the combined tree. No paid Pocket runner, hardware, signing or publication. The existing snake-case Swift lint diagnostics for wire fields remain unchanged.

Local checks completed at 2026-12-27 09:21:19 UTC after 1525 seconds.

## Live DSL checks and draft CI

2026-12-27 16:35:32 UTC. Resumed from `1584d043de56efd8874a036330e383cb914f3d28` on task/GE17-studio-rules with explicit permission for the existing-login live checks, branch push and separate draft PR. Run the six [frozen paired tasks](../DSL06/TRIALS.md) using independent contexts, grade changes with the held-out host and replay tests, and measure any differences in repairs or unrelated edits. Verify Studio's new proposal scopes with disposable game data. Keep the main checkout, draft 18 and paid Pocket runner untouched. Monitor the new PR's normal hosted checks.

2026-12-27 16:44 UTC. The CLI and Studio both confirmed ChatGPT sign-in. The installed compiler and PyBoy were available. Each independent author saw just one disposable project and the frozen goal. Both members of each pair had byte-identical inputs except for the Rust interaction adapter and the opt-in rules file. The first attempt at case 1 stopped at the build tool because of a local harness variable error. I kept the partial measurement, corrected the tool bridge and restarted from clean input. I excluded that interruption from the six responses and repair counts.

Both keeper chimes and both exit diagnoses passed on the first completed response. The Lens cases identified the missing destination and restored exactly one link. The Dock case exposed a difference between the initial replay and the behavior after changing a level. With the original masks, lamp one was already required and lamp four already forbidden. The plain Rust proposal changed only the sound and failed the held-out activation check with neutral masks. The DSL proposal passed that check but used the new condition only when pressing A. It showed an open lift while denying entry for 192 of 256 power values with neutral masks.

I added a [separate rendering check](door-visual.rs) for the plan’s drawing requirement. It reads the last tile actually written at (17, 9) before comparing the result of A with the requested behavior. It runs once per power value with the authored masks and once with neutral masks. Append it to a disposable copy of the starter host harness and run `cargo test --offline --locked --manifest-path host/Cargo.toml -- --exact dock_drawing_and_activation_agree --nocapture` from the built submission. The [original grader](../DSL06/trials.py) stays unchanged.

In a separate exercise, all three live Studio proposals passed. A temporary Swift driver compiled the shipping project, evidence, review and Codex connection code, using the installed author helper and three pristine games. Each request was reviewed and sealed before sending. The selection switched from the Lens keeper to the Dock during each request. The observed changes were the keeper's required mask from 3 to 1, a shared rule requiring lamp eight off for keepers, and a shared interaction sound on acquiring the Lens. Each stayed in the intended file and remained a proposal until applied. Save, reopen and undo passed. Copies built, passed focused host tests, and completed smoke and route in the Rust emulator and PyBoy. No owner projects, credentials, private messages or raw responses are part of the evidence.

2026-12-27 16:48:24 UTC. Local live checks completed after 772 seconds. The [measurements](live.json) include the interrupted run, per-response time and usage when available, content hashes and the Studio results. The original grader passed five of six initial responses. Including the drawing requirement, four passed on the first response and all six passed after one follow-up for each lift. Each repaired game passed the host checks, both emulator replays and all 512 drawing and activation comparisons.

| Frozen task | Relay initial seconds | Rules initial seconds | Relay follow-up seconds | Rules follow-up seconds |
| --- | ---: | ---: | ---: | ---: |
| Lens chime | 42.309 | 45.846 | None | None |
| Dock lift | 56.486 | 58.143 | 63.331 | 133.906 |
| Lens exit | 28.721 | 32.428 | None | None |

Both lift repairs changed the drawing call in `src/game.rs`. The rules repair also passed the room ID through `src/interaction.rs`. All these edits were relevant. The experimental rules solution identifies the sole door in Dock by room and kind. A second door there would need a narrower match. No trial edits were incorporated into the starters.

**Keep the rules starter opt-in.** Neither variant changed unrelated files and both needed one repair. None of the three pairs improved on those measures. The plan requires improvement on at least two. These are three tasks with one model, with the [196 seconds of SDK work](../DSL02/run.json) recorded separately. The hosted results belong to the new draft PR for `task/GE17-studio-rules`. No paid Pocket job, release or merge.
