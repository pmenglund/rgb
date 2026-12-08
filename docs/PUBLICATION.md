# Engineering journal and publication

The owner intends a blog series and possibly videos about Codex-driven reconstruction. Evidence capture is a definition-of-done requirement for every agent, including failed tasks, research, reviews and integration. Use append-only per-task journal under `docs/journal/<task-id>/<run-id>.md` or JSON to avoid shared-file conflicts. Integration compiles summaries; do not fabricate a historical transcript. Planning took place 2026-12-07; exact aggregate effort/token counts are unavailable.

## Following a step

Each pilot task has one progress log at `docs/journal/<task-id>/PROGRESS.md`. The task owner creates it when work starts and appends short, dated updates as the work happens. Open with the goal. Add an entry when a result, decision, or blocker changes what happens next. Close with the outcome and any remaining work. Write for someone following the project who has not read the code.

Link to the relevant run record for commands, measurements, and token usage. When integrating a task's first update, link its progress log from the task row in [the pilot backlog](../PILOT.md).

## Required journal fields
Task/run IDs, agent/model if known, UTC start/end, wall elapsed seconds, active time and token/usage counts if actually available, queue/wait time if measurable, baseline and result commits, goal, hypotheses, commands, tool versions, attempts and failures, decisions and rationale, test/benchmark outcomes, links/hashes of artifacts, actual human interventions, unresolved issues, next steps, 2–3 publication-worthy observations. Distinguish parallel elapsed time from summed task time. Avoid measuring AI productivity against speculative human baselines. Never publish secrets, private logs, or copyrighted assets without rights. No automatic publication without owner approval.

## Evidence and series ideas
- Why RGB: Rust on a constrained handheld; source-informed port and test oracle.
- Compiler feasibility: first ROM, size/timing findings, discarded approaches.
- How agents collaborated: parallel tasks, worktrees, contract decisions and merge evidence.
- Differential testing: first mismatch and minimized reproducer; compatibility dashboard progression.
- Hardware factory: Codex Edition, USB deployment and capture, real limitations and recovery.
- Results: C/Rust benchmarks with methodology, what actually worked, remaining compatibility gaps, human review/effort and lessons.

Capture original demo ROM screenshots and short clips, versions/hashes, script to reproduce, plots and factual captions. Separate observed results from hypotheses; keep publication claims anchored to evidence and report failures. Do not claim the project is fully automated until logs demonstrate it.
