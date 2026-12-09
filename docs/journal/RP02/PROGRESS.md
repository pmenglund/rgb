# RP02 · Render and verify both production games

Started 2026-12-09 04:12:03 UTC from RP01 at
`f40cdd3e7e582b89eabde07471572891a2469814` on `task/RP02-dmg-frames`.
Use the RP00 production inputs and RP01 bus. The working hypothesis is that
freezing pixels at VBlank entry and sampling the map at VBlank exit preserves
the observed one-picture delay. Stop when 66 Lantern frames and 20 Pressure
Plate checkpoints pass the independent oracles, deliberate pixel and input
faults fail at the right frame, and bounded LCD-off stepping recovers.

**04:19 UTC.** Both production cartridges reached their rooms on picture 2.
Pocket starts at cartridge entry and counts only completed pictures. PyBoy
reached the original ready conditions on ticks 86 and 91. With the original
two and three settling ticks, all 66 Lantern frames, held startup and all 20
Pressure Plate checkpoints matched. The shifted input failed at index 3 on the
map and the altered pixel at index 4 on RGB. Both sides are retained locally.

**04:20 UTC.** A separate PyBoy probe checked every Pressure Plate interval
after the door appeared in memory. All 155 maps matched. On the first of the
three settling ticks PyBoy still showed white and Pocket showed the room.
The other 154 pictures matched, including all 152 held and released intervals.
No changes to the route or original checkpoints were needed.

**04:21 UTC.** QA prompted bus-access and STOP regressions and a ten-second
frame stream timeout. Architecture review moved split-cycle bookkeeping
into the bus. Tests now resume every legal base and CB instruction at every
intermediate machine cycle. All 29 core tests passed on both hosts. The
separate CPU verifier repeated 498,000 comparisons.

Run `cargo xtask verify-pocket-games` with the RP00 inputs. The printed
directory contains `games.json`, including hashes and startup cycles. Run
`cargo test --locked --offline -p rgb-emulator` for the timing regressions.
See the [run record](20261209T041203Z.json) and [hardware references](sources.json).

The DMG renderer samples one background row at the end of a fixed 172-dot
transfer. It does not model window, sprites, DMA or mid-row timing. The CPU
reports the last retired registers if a bus operation spans the boundary.
CI and physical hardware results remain separate.
