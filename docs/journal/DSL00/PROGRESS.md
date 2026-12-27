# DSL00 · Plan a Rust game DSL for RGB

**2026-12-27 08:04:30 UTC** · The owner chose Rust and requested a standalone implementation plan for higher-level game logic, with Codex doing most of the programming. Deliver a draft with an authoring example, staged dependencies, compatibility checks and a way to measure authoring work. Test the hypothesis that typed rules can express a real quest using the current SDK, asset format and replay harness. Planning only.

**08:05 UTC** · The shared checkout was at `5903b1a` with unrelated untracked games. Used a new `task/DSL00-rust-game-dsl` worktree from the locally available P23 merge `767eb3a`. Reviewed the saved SDLC planning guide and requested one read-only planner recommendation. Checked the separately developing Studio initiative without changing its accepted documents or code.

**08:06 UTC** · Five SDK tests and three Studio compiler tests passed offline. The host validator accepted Beacon Shift and rejected a contradictory lamp requirement and missing destination in memory. In the existing world the keeper requires lamps 1 and 2 and grants lamp 6. The Crown door accepts exactly one of 256 masks. Checked the ten-room route and the installed-project test that covers old saves.

**08:07 UTC** · The planner recommended typed Rust rules over existing records. Verified the generator and both packaging lists copy SDK files explicitly. Confirmed that the other Studio branch still locates `Room::drone` and tests its precise timing expression at `7a41379`. Keep that example usable independently.

**08:11:22 UTC** · [Draft plan](../../initiatives/rgb-dsl/PLAN.md) ready for review after 412 seconds of elapsed planning time. Verified 25 links, six ordered tasks with exit checks, both shell blocks for syntax, the P23 measurements and the plan digest. The shared checkout advanced independently to the same P23 revision. Only this isolated worktree contains the draft and its [run record](run.json). No implementation, new performance results, CI or integration. Review the proposed scope and adoption criteria before separately authorizing execution.

**2026-12-27 08:13:41 UTC** · Martin Englund accepted the reviewed draft and authorized implementation. Verified its SHA-256 against the planning record. Only the three acceptance fields changed. Execution starts with DSL01.
