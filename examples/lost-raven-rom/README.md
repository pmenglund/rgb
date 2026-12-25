# The Lost Raven

One raven has returned to Odin’s hall. The other has gone silent. Travel with Huginn, light the beacon in Midgard, follow a silver feather through Jötunheim and cross Bifröst to Asgard. Listen for a reply to Huginn’s three notes.

## Play

With the [pinned SM83 toolchain](../../docs/journal/T01/BUILD.md) configured, run these commands from the repository root.

```sh
cargo xtask lost-raven
"$RGB_EMULATOR_PYTHON" -m pyboy --sound-volume 70 target/lost-raven/lost-raven.gbc
```

In [RGB Pocket](../../apps/RGBPocket/README.md), choose **File → Open Cartridge** and select the same 512 KiB file. The 32 KiB intermediate inside the example directory lacks the art banks.

| Action | Cartridge | RGB Pocket |
| --- | --- | --- |
| Start or pause | Start | Return |
| Run or turn back | Left or Right | Arrow keys |
| Jump, then call Huginn for a second jump | Tap A twice | Tap X twice |
| Glide, then drop | Hold A while falling, then release | Hold X, then release |
| Cast rune magic | B | Z |
| Complete a realm | Up at the marked goal | Up arrow |
| Accept or decline the continue | A or B | X or Z |

Frost wisps fall to a burst of magic. Jump over the larger creatures. When the crystals rise in the ice cave, hold a glide to ride the giant’s breath. A cast works during flight and never spends a rune.

Each realm has a high route and a low route with a rune apiece. Visit them in either order or skip them. Turn back before pressing Up at the goal. The first pickup adds percussion and the second adds a second voice, both on the next downbeat. The next realm begins with its own melody and bass.

Hearts show health. Helmets count lives, including the current one. A fall costs one heart and returns you to the last safe platform. Losing the last heart returns you to the glowing checkpoint or the entrance. You keep your runes. The one continue restarts the current realm with three lives, full health, no active checkpoint and only the earlier realms’ runes. Progress lasts for this run.

## Build and test

`cargo xtask verify-lost-raven` builds twice, compares the files and runs the host rules, score tests and four input routes in PyBoy and the Pocket core. Set `RGB_EMULATOR_PYTHON` to the pinned PyBoy interpreter. Local results in `target/lost-raven` include the cartridge, layout, input recordings, RGB captures and music excerpts. Each route directory contains PyBoy stereo WAV and Pocket signed 16-bit little-endian stereo PCM at 48 kHz. The [journal](../../docs/journal/LR01/PROGRESS.md) distinguishes emulator results from the outstanding physical and human checks.

[Game rules](src/game.rs) and the [48 room layouts](src/world.rs) compile for both SM83 and the host. The host exports the same ledges for [art generation](../../tools/rom/src/art.rs). The [packer](../../tools/rom/src/raven.rs) reserves two 8 KiB views per MBC5 bank, with background patterns, tile IDs, attributes and palettes. View 48 also supplies the sprite atlas. The [renderer](src/video.rs) loads each view with the LCD off and scrolls with SCX. Shadow OAM starts at C100. The cartridge publishes state at C200–C211 and a panic marker at C2FF. Tests only read those bytes. The [original score](src/music.rs) writes the cartridge sound registers once per game tick.

This is a local CGB-only build. The program uses the pinned gb-rt startup and its cartridge header. Follow the repository’s [publication](../../docs/PUBLICATION.md) and [hardware](../../docs/workstreams/HARDWARE.md) rules before distribution or hardware testing.
