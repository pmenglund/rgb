# From a playthrough to SPEC.md

Write for a designer who wants to recognize their game and a developer who hasn't seen the conversation. Put the experience first. Keep implementation suggestions distinct from agreed behavior.

## Start SPEC.md with the RGB Studio header

Put this exact YAML structure at the very top of every new spec, including a draft or a spec-only handoff. Replace the three example values. The opening `---` goes on line one. Omit the code fences in the actual file.

```yaml
---
rgb:
  name: windmail
  template: blank
  target: dmg
---
```

Follow the closing delimiter with the Markdown title and game brief. Use only these three unquoted fields with two spaces of indentation, one value each. Keep explanations, review records, paths and instructions in the body.

- `name` is the proposed folder and package name. Use 1–64 lowercase ASCII letters, digits, hyphens or underscores starting with a letter. Avoid the dependency names `rgb-game`, `rgb-hal`, `rgb-target`, `gb-rt`, `gb-bank` and their underscore spellings. Keep the designer's full title in the heading.
- `template` is one of `blank`, `top-down`, `platformer`, `dungeon`, `relay`, `relay-rules`, `guards`, `layers`, `objects` or `camera`. Pick the closest fit and explain why in the handoff.
- `target` is `dmg` for the original Game Boy, `hybrid` for both monochrome and color hardware, or `cgb` for Game Boy Color only. Default to `dmg` if there is no color requirement. Specify the intended palette and fallback behavior separately. The target selects a cartridge flag and does not add color rendering.

Check that the final header agrees with the body. Keep accepted files intact when resuming an older design. Studio can import a headerless spec with manual choices.

## Check the RGB fit

- Target a standalone Rust game using RGB. The screen is 160×144 pixels (20×18 visible 8×8 tiles). Use the D-pad, A, B, Start and Select as needed. Show how the important action reads at this size. Give critical cues a shape, motion or text signal that works without color or sound.
- Check the intended version. In an existing game inspect `rgb.toml`, its guide and tests. For a new game consult the trusted installation's `rgb new --help` or the corresponding RGB checkout's README and `crates/xtask/src/starter.rs`. Versions differ and help may omit choices. If unavailable, label the suggestion provisional and give Codex the check to perform. Keep the interview moving without installing tools or running project code.
- Choose by the main action. `blank` starts with directional movement, `top-down` has a switch puzzle, `platformer` has running and jumping, and `dungeon` has linked rooms, enemies and items. Use `relay` for linked switches and doors, `relay-rules` for editable Rust interactions, `guards` for linked events or `layers` for separately editable collision and walk cycles. Choose `objects` for reusable players, sentries and items with per-instance overrides. Choose `camera` for a scrolling world with four sections you can paint with `rgb edit`. The dungeon starter uses `rgb edit` for its maps and sprites. Name one suitable starting point, what to keep or replace, and which mechanics need custom Rust. If a feature is uncertain, record what to verify and a smaller option for the designer to consider. Don't silently cut it or promise engine support.
- Describe creation as a future step. Studio creates the game once in a new folder. Keep the source design separate. When an existing game is already open, work from its actual settings and skip creation.

## After design acceptance

Tell the designer to choose **New Game From Design…** in RGB Studio, select `SPEC.md`, review the suggested folder name, template and hardware, and choose a parent directory. They can include the adjacent `INTENT.md` if it belongs to the game. **Create Game** makes a working starter with copies of those documents. **Open in Codex** opens that project folder. It sends no prompt.

Offer a planning request they can paste, such as “Read the accepted SPEC.md and inspect this RGB starter. Plan the first playable version in this project, with checks for the signature moment and retry or continuation. Point out any differences between the spec and actual project settings. Show me the plan before coding.” Do not ask Codex to run `rgb new` again.

## Suggested spec shape

Use the project's conventions. Combine sections where that reads better. Fill them with concrete decisions, no empty fields or generic promises.

1. **Title and review.** Draft or accepted, date, intent source and version, and review record when accepted. Include the accepted brief in the spec itself. State that acceptance covers the design alone. Planning and implementation each require their own request.
2. **First playable game.** Define the complete small experience, content counts, what can wait and what success feels like. Include a brief example round from the starting state. Identify a question for a real playtester, such as “When did you decide it was worth risking the shortcut?”
3. **Screen and controls.** Describe the view, starting layout and positions, obstacles, goal, indicators and feedback. Diagram or list the first room, encounter or puzzle when useful. Account for each used button in each relevant state, including press, hold and release where they differ.
4. **Rules.** Give important behaviors stable IDs. Specify triggers, conditions, state changes and visible results. Include relevant starting values, limits, movement, timing, collision priorities, progression, scoring, endings, retry and what persists. Mark adjustable starting values separately from fixed rules. For randomness, provide a repeatable example setup.
5. **Presentation.** List the original art, animations, text and sound cues the first version needs, what can be a placeholder and what must be recognizable. Preserve attribution information for supplied material.
6. **How to check it.** Map each required rule to an observable playtest with a starting situation, inputs, expected change and on-screen evidence. Include the main route, a blocked or unexpected action, and reset or continuation. Separate subjective playtest goals from pass/fail checks.
7. **RGB handoff.** Record the target, suggested starter and rationale, how to start from the imported project, known gaps, and future verification steps. Typically build with `rgb build`, run deterministic scenarios under `tests/*.json` with `rgb test`, then try the signature moment with `rgb play` in the game directory. Identify the states or frames worth capturing. Specify listening checks separately. Don't invent inspection field names, assert unmeasured timings or claim that tests have run.

## A check worth handing off

Suppose the designer decides a flash spends one charge per press.

| Check | Starting point and input | Observable result |
| --- | --- | --- |
| C1 · Flash (R1) | Two charges, moth on the bridge. Press A and keep holding. | The moth flees, one charge icon clears, and holding spends nothing more. |
| C2 · Empty (R1) | Zero charges, moth on the bridge. Tap A. | The empty indicator blinks. The moth stays and the count remains zero. |
| C3 · Retry (R2) | From the loss screen with no charges, tap Start. | Play resumes at the bridge entrance with two icons lit and the moth back. |

Before delivery, mentally follow the inputs from a fresh start. Can the player reach the goal with the stated layout and resources? Does every example agree with the rules, including the final charge and the retry? Can a second person tell whether each check passed? Resolve contradictions with the designer. Put remaining optional ideas under “Later” and keep genuine blockers visible in a draft.
