# AUD00 · Plan audio authoring in RGB Studio

**2026-12-29 07:00:53 UTC** · Plan only. The author must be able to compose effects and music from blank editors, attach them to shared objects, individual placements and rooms, and verify the result in a built game. Check the accepted Studio and Rust rules decisions, existing compiler, native starter, VM and Pocket. The working hypothesis is that one set of authored assets can drive both editor previews and cartridge playback.

**07:01 UTC** · The isolated worktree was clean at `c663c78`. Created `task/AUD00-studio-audio-plan` after the sandbox prevented the first Git ref write. Asked the same read-only planner from the exploratory review to check composition and room transitions. Verified the two-room starter, the fixed object records, the authored document size cap, the save transaction and the rule runner's private inputs. The baseline tests exercise existing behavior only.

**07:04 UTC** · Wrote the [standalone draft](../../initiatives/rgb-studio/audio/PLAN.md). Both composition editors work from empty assets in the proposed workflow. Room transitions resolve separately from resets and saves. The playback prototype must establish the clock, bank access and resource costs before the editor format is fixed. External format support follows native authoring.

**07:05:54 UTC** · After 301 seconds, checked six milestones and their exit criteria, 45 local link occurrences, registered task names and three shell blocks. Existing offline Rust tests had 123 passes, six ignored and zero failures. The [run record](run.json) covers planning only. The proposed player, editor, integration and hardware checks remain unrun. Awaiting draft review. No product code or accepted documents changed.
