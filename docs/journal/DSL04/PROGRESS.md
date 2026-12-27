# DSL04 · Teach a new reaction without changing the engine

**2026-12-27T08:26:59Z** · A chime on a single flag transition should need one authored rule edit. Check every pulse and verify reuse with a guard event. [Plan](../../initiatives/rgb-dsl/PLAN.md) · [Run record](run.json)

**2026-12-27T08:28:36Z** · Generated a fresh game and ran the three host tests before and after the optional patch. Only a successful new Lens grant changed the pulse. All other sounds, saves and 3,682 replay ticks matched the original. Reversing the patch restored the source exactly on Mac and Linux. The linked guard test passed for three groups. A separate archive of Studio revision 9c8ca14 passed its original guard, layer and patrol checks.
