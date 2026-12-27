# DSL03 · Run Beacon Shift with typed rules

**2026-12-27T08:20:26Z** · Compile the same world and frame loop with a different interaction module. Preserve state, timing, pictures, saves and the P23 budgets. [Plan](../../initiatives/rgb-dsl/PLAN.md) · [Run record](run.json)

**2026-12-27T08:23:40Z** · The NPC and door pass stayed under all P23 limits. All five interactions together used less fixed ROM than that intermediate build. Extracting the reference interaction module changed native bytes, so both the untouched P23 builds and the new plain starter served as controls. Compared every picture, frame counter and inspection field for route, smoke and sentry contact. Both pairs matched on 3,682 ticks. V1 restoration, explicit upgrade and v2 reopening passed in both new games.

**2026-12-27T08:26:37Z** · QA found a legacy parser omission and requested stronger coverage of room reorder, sound and comparison identities. Both CLIs now generate the new template. Booted both games with room 1 at slot 9, restored the blocked v1 position to spawn, upgraded on Select and reopened v2. A generated host test captured the Dock lift denial and confirmation, including pulse envelopes. Captured the two pairs of cartridge identities.
