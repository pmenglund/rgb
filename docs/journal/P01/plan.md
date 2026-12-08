# P01 · Lantern Room

Start 2026-12-08 04:13:08 UTC at `695f5d4`. V02 provides the cartridge interpreter and frame adapter. The hypothesis is that the same short game script can drive a visible interaction at identical frame boundaries in both runtimes.

## Implementation and evidence

Build an original, playable room with a walled perimeter, a player and a lantern. Fresh directional presses move one tile. A press of A beside the solid lantern starts identical bytecode in the pinned C GBVM and Rust VM. The script writes 1 to global zero, waits a logical frame, writes 2 and stops. Each value changes the lantern's visible appearance. Native game code handles movement and rendering in both cartridges.

Compare physical button input, collisions, script state, map cells and all 160 × 144 pixels against an independent replay. Account for the display frame between a VBlank update and its completed scanout. Observe actual VBlank interrupts. Deliberately break collision and script identity. Build from clean locations twice and replay locally on Mac and Linux. Save a screenshot and the evidence manifest. Benchmark the production ROM separately in B02. Hardware, Cloud and hosted CI stay pending.

## Progress

P01 owns the game assets, two small game shells, replay verifier and this journal. Check the C link early because B01 found limited fixed-bank space. Use a banked native shell if needed and keep the upstream VM unchanged. QA and architecture review precede the implementation commit. Verify from a clean clone and commit closeout before B02.
