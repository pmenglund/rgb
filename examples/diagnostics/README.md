# Pocket diagnostic cartridges

Use the [pinned target shell](../../reference/rust-target.json) with the target
dependencies already fetched. From the repository root run
`python3 -B tools/pocket/build-diagnostics.py /tmp/pocket-diagnostics` with a
fresh destination. The builder selects one scene per build, prepares a clean
workspace and checks the lockfile. Each scene produces a regular cartridge
and a second one with a matching inspection descriptor. The bank test adds
six constant marker banks and updates both checksums before packaging.

Play nine completed pictures. Hold Right on pictures 4 through 6 and release
for 7 through 9. The initial scene appears on Pocket picture 2, with game
update 0. Each input changes the next picture, so Right affects 5 through 7.
The inspection fields describe what the player sees on the completed picture.

| Case and object field | Expected result |
| --- | --- |
| `sprites.winning_tile` | The leftmost black tile 3 covers the overlap. Right aligns the objects so the earlier dark gray tile 2 wins. |
| `window.scroll_x` | Background scroll changes from 1 to 5. At row 48 the striped window moves from x=80 to 64. |
| `interrupts.phase` | VBlank wakes HALT. With each interrupt the top left tile alternates between light gray (0) and black (1), independent of input. |
| `banks.marker` | Reading address 0x4000 returns 2, then 3 while Right is held. The top left tile changes from dark gray to black. |

The [compatibility check](../../compatibility/rgb-pocket/README.md) runs both
builds and checks the field values and rendered pixels separately.

## Color scenes

The same command also builds two CGB-only scenes. Play fourteen pictures,
holding Right on 8, 9 and 10. Expect the change on 9 through 11. Picture 2
is the first complete scene on Pocket. PyBoy settles on sample 6.

| Case and object field | Expected result |
| --- | --- |
| `palette.blue` | The upper left square turns from red (0) to blue (1) while the tile index stays fixed. |
| `graphics.attributes` | General DMA copies a vertical stripe from work RAM bank 3 to video RAM bank 1. The green stripe moves from the left edge (8) to the right (40) when the tile flips. |
