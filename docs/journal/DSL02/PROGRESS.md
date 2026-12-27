# DSL02 · Add typed rules and world diagnostics

**2026-12-27T08:16:38Z** · Fixed-size outcomes and typed transitions can express both gates without running game code in the editor. Require all 256 states, misuse tests and installed SDK inputs. [Plan](../../initiatives/rgb-dsl/PLAN.md) · [Run record](run.json)

**2026-12-27T08:18:55Z** · The SDK passed seven integration checks plus two compile-fail examples. The editor and real build reported the same room, object and field for an invalid target, lamp conflict and bad text, keeping the prior cartridge. Both emulators passed the unchanged game. Its production ROM remained byte-identical to DSL01.

**2026-12-27T08:19:54Z** · Foundation reproduced the pinned C reference ROM. Independent architecture review identified ambiguous no-effect results. Added Rule::is_valid for host diagnostics and checked contradictory and unrelated events separately. All SDK tests and Clippy passed again.
