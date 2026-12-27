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
