# Codex agent instructions

Read INTENT, ARCHITECTURE, PILOT, docs/LICENSING, docs/COMPATIBILITY and docs/PUBLICATION before work. Use pinned upstream source as a direct reference where permitted. Record source path, commit, lines/symbols and SPDX license for derived logic. Do not translate copyleft or unknown-license files into permissively licensed code without review. Preserve upstream notices.

## Autonomous workflow
- Claim one backlog task; name branch `task/<id>-<slug>`. Use separate worktree or isolated cloud checkout. Never assume shared mutable working directories. Work only in owned paths; propose cross-contract changes to integration owner first.
- Start by stating acceptance criteria, dependencies, hypotheses and UTC start time. Record baseline commit, environment/toolchain versions, commands and evidence. Use bounded retries; distinguish infrastructure failure from product failure.
- Implement smallest coherent change; run formatting, lint, tests and relevant compatibility/performance checks. Independent review and CI are required before integration. Never disable tests or change oracle expectations to conceal discrepancies. Any intentional divergence requires an ADR and explicit approval.
- Record UTC end time, observed wall-clock duration, active time if measurable, test/benchmark results, artifacts, failed approaches and human interventions. Never invent timings/token usage; record unavailable fields as null. Update only your task log; integration agent derives aggregate status.
- Use machine-readable evidence; preserve deterministic seeds, failing bytecode, minimal reproducers, trace excerpts, screenshots/video and ROM hashes. Store large artifacts in CI with manifest, retention and durable publication selections. Do not leak credentials, proprietary data, or private prompts into reports.
- Escalate material architectural, licensing, budget, safety or hardware issues; do not seek human review for routine changes that pass gates. Do not use privileged local hardware runner for untrusted PRs. Do not flash a cartridge unless explicitly allowlisted by the owner.
- At completion produce a short PR summary, commands to reproduce, links to evidence, known limitations and publication notes. Integration agent validates dependencies, resolves merge conflicts and runs merged-tree checks; do not mark success without evidence.
