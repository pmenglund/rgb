# OBJ01–OBJ06 · Reusable objects

**2026-12-28 21:21:41 UTC** · The owner requested execution of the [full sidebar and objects plan](../../initiatives/rgb-studio/objects/PLAN.md) at `8cfabc6`. Started from main `551e05a` plus the planning history in an isolated task checkout at `fe9aefe`. Preserve the reviewed plan, existing games and save IDs. First prove that a Rust resolver can produce the same assets as flat worlds, then verify the two-room game, all five outlines, sprite sheets, editable roles, world and event navigation, Pocket identity and scoped changes, migration and distribution. The build depends on installed Rust and Apple tools, the offline target kit and emulator. Independent review and CI are separate gates before integration.

## Compiler and data contract

The implementation uses one shared Rust resolver with a transient projection for authoring and rule tests. IDs are project-local ASCII tokens. A single player consumes no slot. Conversion requires a byte-for-byte match of tiles, cells and records before returning any data. Only the Objects starter interprets enemy record byte 4 as a selectable interval. Original Relay and Relay Rules still generate the fixed patrol.

The two-room parity fixture, rename, missing IDs, duplicate IDs, dangling references, unused defaults, explicit pins, page expansion, blocked placements, invalid coordinates, room order, retired save IDs, full room and 120-definition/24-room tests passed. The native and Python workbench guards reject reads and writes for v3. The native regression also covers a world replaced while the server is open. The initial test expected a v3 server URL. The command correctly refused to start, so the test now checks startup rejection and exercises a running v2 server separately.

See [authoring](../OBJ02/PROGRESS.md), [roles](../OBJ03/PROGRESS.md), [navigation](../OBJ04/PROGRESS.md), [Pocket](../OBJ05/PROGRESS.md) and [adoption](../OBJ06/PROGRESS.md). One isolated task branch carries all six dependent steps so a standalone checkout contains the format, editor and matching compiler.

## Local verification and review

The [machine-readable run record](run.json) contains the baseline, commands, source references, results and cartridge comparisons. The execution request covered OBJ01 through OBJ06. It did not change the plan’s acceptance metadata.

The architecture review found missing native distribution inputs and a brittle source substitution. Both archives now contain every Swift source referenced by Studio. The starter ships its own runtime. The UX review led to a single scrollable outline, transient search disclosure, placement feedback, keyboard and accessibility improvements, terrain-aware deletion guards and cancellable copies. The security review led to file-descriptor-relative copies, verification of both file trees and known Cargo build inputs. All three reviewers rechecked their repairs with no remaining actionable findings.

The optional private Linux preview test, live VoiceOver walkthrough, hardware and external CI are separate from local verification. No remote model or hardware was used for the tests. Run the applicable Foundation, Native RGB and RGB Pocket checks before integrating. The new game is opt-in. An older RGB command now receives explicit upgrade guidance in Studio. Distribution of the generated game still requires the repository’s publication and cartridge-header review.
