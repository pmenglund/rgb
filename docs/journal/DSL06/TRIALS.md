# Compare authoring on the two starters

This is a paired, three-task experiment. It uses the [cases frozen before SDK development](../DSL01/tasks.json). A passing rehearsal of the grader is evidence about the tests. Only independent authoring runs can establish first-pass correctness or editing effort.

## Run the experiment

Use the same checkout, compiler, emulator packages, model, reasoning effort and tool access throughout. Start at the repository root with RGB and PyBoy set up. Create a fresh directory for each complete repetition.

~~~sh
parent=$(mktemp -d)
suite="$parent/runs"
python3.13 -IB docs/journal/DSL06/trials.py prepare "$suite"
~~~

Give each participant only their own case directory and its printed goal, in order from case-1 through case-6. Use a fresh context and a clean, isolated checkout every time. Keep the harness, manifest, siblings, prior answers, lesson and original source checkout out of view. Provide the same installed RGB commands. The two variants start with identical guides, game names, worlds and golden files. The link cases start with the same broken destination. The chime runs start with ordinary Rust, the door runs with rules, and the link runs with ordinary Rust.

Keep the harness outside the participant's workspace. After each response, copy the proposed edits back to that case and run the following command with its number.

~~~sh
python3.13 -IB docs/journal/DSL06/trials.py score "$suite/case-1"
~~~

The grader prints changed paths before testing. It rebuilds an independent copy, checks the real game's pulse sequence using the recording port and replays both smoke and route in both emulators. [The door test](door.rs) temporarily clears the Studio masks in memory to isolate the new rule. The link task requires an exact repair and a separate review of the diagnosis. Check that the participant identified Lens, the invalid Crowm link and its missing destination. Only run the grader on trusted local edits.

## Record the result

For each attempt record the case, variant, model, effort, UTC start and finish, elapsed seconds, available tokens, correctness, repairs and changed files. Use null for unknown values. Preserve failures and retries individually. Count a repair each time the author needs a follow-up to correct the result. Review each path outside the primary file for relevance, including new regression tests. A changed path alone does not establish an unrelated edit. Review generated file changes, game behavior, drawing versus activation and the diagnosis independently. Keep private prompts, answers and credentials out of the journal.

Only recommend expansion when all six runs pass, at least two paired tasks improve on repairs or unrelated files, and neither measure regresses in the remaining task. Report small samples and the one-time SDK investment separately. Keep the starter opt-in when the evidence is incomplete or tied.
