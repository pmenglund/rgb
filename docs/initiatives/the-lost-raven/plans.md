# The Lost Raven

Build a full-color Rust cartridge that tells a complete story in 10–15 minutes. Odin sends the Viking and Huginn to find Muninn. Light Midgard’s beacon, ride the giant’s breath to recover a feather in Jötunheim, then cross Bifröst in Asgard. The [accepted brief and sketches](https://chatgpt.com/space/page_973a220e674c8191b07e3a5234aa9022) describe the art direction and route checks.

## Plan layout

The [performance follow-up](performance/plan.md) measures and reduces CPU and memory use in RGB Pocket with the same cartridge.

Each directory holds a single child plan. [Cartridge](cartridge/plan.md) owns integration and acceptance. [Art](art/plan.md), [score](score/plan.md) and [Pocket](pocket/plan.md) can proceed independently against those interfaces. The [LR01 journal](../../journal/LR01/PROGRESS.md) records commands, evidence, limitations, review and recovery. Use run.json for UTC timing, versions, hashes and target results. Keep large local evidence under target/lost-raven.

## Progress

- [x] 2026-12-11 01:43 UTC. Accepted defaults, checked baseline and identified dependencies.
- [x] 2026-12-11 01:58 UTC. Played the first crossing in PyBoy and measured the fixed program.
- [x] 2026-12-11 02:04 UTC. Integrated original graphics, score, Pocket sound and the three realms.
- [x] 2026-12-11 02:29 UTC. Verified the same cartridge in both emulators and addressed both independent reviews.
- [ ] Time a first playthrough with a new player.
- [ ] Identify an owner-approved cartridge, verify the same build on Chromatic and record listening evidence.

## Decision log

Use a standalone no_std Rust game like Pressure Plate. Keep the existing VM, tracker and replay formats stable. A frame-driven score can live in fixed ROM while the renderer switches banks for art and maps. This avoids an interrupt racing a mapper change. The CGB-only MBC5 package must reject overflow and write correct header and global checksums. Ship no third-party art or music. No public ROM redistribution or cartridge write is authorized.

## Surprises and discoveries

This checkout has CGB video but lacks Pocket audio. A headless tone check alone cannot verify Mac playback. The separate launcher on local main is outside this baseline.

## Acceptance and next action

Check grounded and gliding casts, reverse traversal, optional pickups in either order, ordinary checkpoint recovery, a single continue that clears only the current realm, and a fresh run. Test zero and six runes through the ending. Compare stable scenes and sound changes in PyBoy and Pocket. Record the hash, elapsed play time and physical observations separately. Run root and Pocket tests, formatting and lint. Review before integration. If the hardware is absent, leave that result pending.

## Outcomes and retrospective

The local cartridge and Mac playback are implemented. An optimal route took about four and a half minutes. Backtracking for both runes in each realm took about eleven minutes. The next step is a first-time playtest and an owner-approved hardware session. See the [test results](../../journal/LR01/PROGRESS.md) before changing the difficulty.
