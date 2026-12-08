# P01 · Lantern Room

The player moves around a room with the directional pad. Press A beside the lantern to light it. The C and Rust cartridges will execute the same bytes for the two-stage lighting event. The replay will check what the player sees and when it changes. [Plan](plan.md)

## Play the same room on both runtimes

After boot, both cartridges accept input without a test harness. The directional pad moves one tile per press. Walls, pillars and the lantern block movement. Pressing A when adjacent starts the same 12-byte script in the fixed ROM window on both cartridges. The script changes global zero to 1, waits, changes it to 2, then stops. The native shells draw the appropriate lantern tile from that value. [Rust build and controls](../../../examples/demo-rom/README.md)

C reached the playable room on emulator frame 74 and Rust on frame 85. After aligning the start of play, the 66-frame controller replay matched every visible pixel, visible map cell and recorded state on both cartridges. Each frame had one VBlank interrupt. Lighting the lantern produced intermediate and final states on relative frames 38 and 39, with each visible on the following completed scanout.

[Full comparison](comparison.json) · [Lit room at native resolution](lit-lantern.png) · [Run record](demo-run.json)

QA extended the replay to include walking into a pillar on frame 63. Architecture review found a direction held at power-on could move the Rust player one frame early. Both games now take their first controller sample after the first gameplay update. A separate boot test holds Right and checks the first three updates.

The production cartridges omit the eight-byte replay snapshot and its per-frame writes. Both displayed the same 66 frames as the replay builds on Mac and offline Linux. The first fully rendered room appeared on physical frame 75 for C and 86 for Rust. B02 can use these production cartridges to measure gameplay.

A clean clone of `530afd7` reproduced the playable ROM. QA and architecture rechecked their findings. Hosted CI, Codex Cloud and the physical Chromatic run remain pending. [Measured tokens](token-usage.json)
