# DSL07 · Room-specific door rules

2026-12-27 20:06:06 UTC. Start from ca84e42 on task/DSL07-room-door-rules. Give the drawing and activation paths one room-aware gate, link a selected Studio door to its requirement, and exercise every lift over all 256 power states. A stable room ID should keep the gate attached when rooms move. Check that a local edit leaves a second room unchanged, existing relay games still work, and the opt-in starter retains the route, comparison and cartridge budgets. Depends on the integrated Studio and relay templates, the host tests, the SM83 toolchain and both emulators. [Trial evidence](../GE17/PROGRESS.md)

## Cartridge and Studio checks

The first candidate evaluated the whole interaction to choose a door tile. That added enough work to separate the Rust and PyBoy results at step 12, frame 216 of the route. The Rust runner was one update ahead. The final adapter constructs one guard from the same authored requirement used by drawing. Only an actual interaction chooses dialogue, a sound or a transition. This preserves the timing checks without changing the replay, map format, SDK or goldens.

Studio now opens the requirement for a selected door, shows the origin and destination IDs, and follows an explicitly requested source link from Pocket. The rule editor scrolls to a uniquely identified function. The native test exercised a Unicode edit, another jump, undo, a captured Lens door and the existing keeper workflow. New projects can try the [Dock lesson](../../../examples/pressure-plate-rom/templates/relay-rules/rules.md#give-one-route-an-extra-condition). Existing projects keep their own source.

Both generated games matched on 2,982 route ticks, 422 smoke ticks and 278 contact ticks. The host port observed actual tiles at each of 18 doors, pressed A and compared the resulting room and clock across 256 power values with the original masks and again with neutral masks. Giving only the drawing call the wrong room ID in a disposable copy of the Dock lesson made the test fail at power 0. The open tile was 9 but the player remained in Dock. The unchanged test succeeded on the real implementation.

## Reproduce

From the checkout, use a fresh destination and the pinned target tools and PyBoy. Run the following commands on a Mac with the Pocket and Studio prerequisites.

```sh
set -eu
cargo xtask verify
tools/rgb doctor --json --pyboy
RGB_STUDIO_TARGET_CLI="$PWD/tools/native/target/release/rgb" cargo xtask verify-studio
work=$(mktemp -d)
rgb=$PWD/tools/rgb
for variant in relay relay-rules
do
    "$rgb" new --template "$variant" --name beacon "$work/$variant"
    (cd "$work/$variant" && "$rgb" build && "$rgb" test --compare)
done
RGB_RELAY_TEST="$work/relay" RGB_RULES_TEST="$work/relay-rules" cargo test --release --offline --locked --manifest-path tools/studio/Cargo.toml --lib route::rule_parity -- --exact --ignored
cd "$work/relay-rules"
cargo test --locked --offline --manifest-path host/Cargo.toml
patch -p1 < host/dock.patch
cargo test --locked --offline --manifest-path host/Cargo.toml --features dock
"$rgb" test --compare
```

## Independent review

2026-12-27 20:24 UTC. UX review found no actionable issues with opening a rule, explicitly choosing a function, typing or undo. QA pointed out that the IDs in the original Studio test also happened to be room positions. Swapping Lens and Crown in the fixture moved the keeper's dialogue from page 15 to page 18 and the existing route caught it. I kept the replay unchanged and swapped Intake and Turbine in a newly generated project instead.

The updated Xcode test focuses a simulated Pocket capture tied to the built cartridge. Intake now appears at index 2 and its lift still leads from ID 1 to ID 2. Both the inspector and proposal report the correct permanent IDs. The default handoff and explicit interaction link agree with the chosen source. Both focused tests passed without skips. QA verified the repair. The clean-install check uses the installed game's original order.

The two unsigned Mac apps and the private CLI built together. Each app's recorded peer hash matched the other executable. A new game made by that CLI included the Dock lesson and passed the host suite. These builds remain local. The experiment's earlier patch and its original submissions belong to the corresponding historical checkout.

## Outcome

2026-12-27 20:25:24 UTC. Local verification finished after 1,158 seconds of wall time. [Run record with commands, measurements, ROM hashes, reviews and limitations](run.json). Implementation commit `05676c778509c1844e8afed41df7cdf3015b2ae7` passed the foundation and Studio checks. Rust formatting, Clippy, Swift lint and 175 Rust tests passed. The installer exercised both starter variants, both lessons and a clean macOS toolchain with a full compiler receipt. The external toolchain on the development Mac lacks that receipt. Its cartridge hashes and route statistics matched the clean installation exactly.

Review added one Xcode test case within the existing handoff test. The clean-install run used the original archive with the updated test from the checkout. The reviewed archives changed only the Swift test source and bundle manifest. The regenerated native package also built a new game and passed all four host tests.

Use the [Dock example](../../../examples/pressure-plate-rom/templates/relay-rules/host/dock.patch) to try the change. The host suite checks all lamp states. A normal route replay checks the recorded journey. Run hosted CI before integrating. This branch is local, with no changes to installed apps, existing games or hardware.
