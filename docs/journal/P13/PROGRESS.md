# P13 · What changes when the player leaves the tile grid?

## 2026-12-25 04:41 UTC

P12 let authors edit the art and inspect a game. The hero still occupied a background tile and the starter had one room. For P13 we are making a small original adventure, Ember Vault, with smooth movement, an animated guard and a key that works in a different room. [Plan and acceptance checks](plan.md)

The existing FrameIo interface already accepts sprite memory and palette writes. We can put the drawing and input APIs in a new Rust crate without modifying the VM or target adapter. A separate screenshot assertion should detect when the screen disagrees with a correct inventory flag.

## 2026-12-25 04:48 UTC · The cost of a key

The first cartridge booted and passed the offline preview. A frame trace showed the inspection counter holding through 11 frames on the 80-frame leg that collected the key. The game was rebuilding the entire room with the LCD off. Drawing just the two affected background cells reduced the hold to one frame. The SDK then cached the four bytes for each of 40 object slots. A walk now sends only the changed bytes. A repeat through the pickup had no held frames. Room changes still blank the LCD while the map is replaced. Inspection marks the picture unavailable during that interval.

## 2026-12-25 04:54 UTC · A route worth keeping

The first complete replay took 17 steps. It tried the locked exit, crossed the crypt, brought the key back, opened the vault and restarted. Eight picture checks passed against seven different reference images. The final check reuses the first hall picture. A separate nine-step replay starts back across the crypt 30 frames sooner. The bat catches the player on the way out, and the player keeps the key.

A clean generated Ember Vault used 7,064 bytes of a 32 KiB production cartridge. Inspection used 7,514 bytes. Rust lint suggested integer ceiling division and a fixed-size RGB chunk iterator. Both work on the pinned toolchain. The offline preview matched the original production build after those changes.

## 2026-12-25 04:58 UTC · Two clocks in the prototype

The deliberate mismatch passed the state assertion for the hall, then reported 3,524 different pixels at frame 102, starting at (18, 25). Compare the [actual hall](prototype/hall.png) with the [vault](prototype/vault.png) and the [red overlay](diff.png). The negative test also checks that the reference survives and that a passing run clears the failure files. An input-only step now works during a transition. Checking state or pixels still requires a completed frame.

The [PyBoy trace](prototype/observation.json) starts at frame 98. Across 781 subsequent ticks the game published no repeated adjacent update IDs. Four changes of map, including restart, each suspended publication for 13 ticks. This measures consecutive inspected frames. It does not measure physical refresh rate. The first eight OAM bytes in each record describe the two objects at the instant of sampling. VBlank can already have prepared the next picture.

| PyBoy frame | Picture | Hero in pixels | Key | Vault unlocked |
| ---: | --- | --- | --- | --- |
| 102 | [Hall](prototype/hall.png) | (72, 72) | False | False |
| 347 | [Walk](prototype/walk.png) | (119, 72) | False | False |
| 355 | [Crypt](prototype/crypt.png) | (117, 72) | False | False |
| 481 | [Pickup](prototype/pickup.png) | (29, 72) | True | False |
| 614 | [Return](prototype/return.png) | (27, 72) | True | False |
| 752 | [Vault](prototype/vault.png) | (30, 72) | False | True |
| 852 | [Win](prototype/win.png) | (120, 72) | False | True |

Pocket steps completed pictures. On the production ROM the gap between two pictures during the first change of room was 890,044 cycles. A normal picture takes 70,224. Driving Pocket with the raw PyBoy durations after the first hall image missed the chest. Using game-update deltas alone still gave different intermediate positions. These clocks are not interchangeable. No reference was loosened or replaced.

A separate [Pocket replay](../../../tools/pocket/test-dungeon.py) walks to the walls and approaches the chest facing right. It checks the key tile, the original hall, win and restart images, and every picture in the stream by comparing a rolling SHA-256 across both builds. The 1,002 pictures after startup were identical between production and inspection. [Pocket measurements](prototype/pocket.json)

## 2026-12-25 05:03 UTC · Review changed the walk

The first route checked that a locked door kept the hero in the hall. QA noticed the hero could stand on the bars. A locked arch now blocks the full eight-pixel sprite, so the hero stops at x=136. That shortens the return journey by eight pixels. Both routes release Left eight frames earlier. The seven original reference pictures still match. A new [locked door picture](locked.png) guards the boundary. A third script checks a hit before pickup and the original patrol script checks one afterward.

Both reviews flagged stale differences after a failed retry. Failure images now clear before parsing the next attempt. Architecture review led to an explicit template directory and a renderer callback that invalidates inspection before loading a room. The renderer reports when the LCD restarts. The game requests redraws without tracking LCD state. QA also prompted a Pocket route in the offline authoring gate. It checks the locked arch, key, return map, vault, win and restart.

The revised build uses 7,199 bytes in production and 7,642 with inspection. The [final trace](observation.json) covers 773 PyBoy ticks after boot, 52 without inspection across four map loads and no repeated IDs on adjacent inspected ticks. The [final Pocket replay](pocket.json) produced 994 identical RGB pictures after startup across the two builds. Comparing the wrong room still gives [3,524 red pixels](diff.png). The earlier measurements above refer to the prototype and have their own hashes.

| PyBoy frame | Picture | Hero in pixels | Key | Vault unlocked |
| ---: | --- | --- | --- | --- |
| 102 | [Hall](hall.png) | (72, 72) | False | False |
| 192 | [Locked](locked.png) | (136, 72) | False | False |
| 339 | [Walk](walk.png) | (119, 72) | False | False |
| 347 | [Crypt](crypt.png) | (117, 72) | False | False |
| 473 | [Pickup](pickup.png) | (29, 72) | True | False |
| 606 | [Return](return.png) | (27, 72) | True | False |
| 744 | [Vault](vault.png) | (30, 72) | False | True |
| 844 | [Win](win.png) | (120, 72) | False | True |

## Reproduce the measurements

Use a fresh output directory and a configured RGB checkout. The examples below assume the default managed PyBoy environment and Cargo target directories.

```sh
tools/rgb setup --pyboy
root=$PWD
game=$root/target/ember-vault
tools/rgb new --template dungeon "$game"
(cd "$game" && "$root/tools/rgb" build && "$root/tools/rgb" test && "$root/tools/rgb" load --dry-run)
journal=docs/journal/P13
~/.local/share/rgb/sm83/emulator/bin/python -B "$journal/observe.py" "$game" > target/observed.json
cmp target/observed.json "$journal/observation.json"
cargo build --release --locked --offline --manifest-path pocket/Cargo.toml --bin rgb-pocket
python3 -B tools/pocket/test-dungeon.py "$game" pocket/target/release/rgb-pocket > target/pocket.json
cmp target/pocket.json "$journal/pocket.json"
cargo xtask verify-starter
```

The name `ember-vault` sets the production header. The four-template authoring suite uses the shorter name `dungeon`, so its digest differs. Run `rgb test` in a generated game to compare pixels. The golden images in the template contain only the art. The eight matching PNGs in this journal also contain the inspection ROM digest and state. [Draft for the blog](BLOG.md)

## Sources and publication

Ember Vault, its sprites, maps and game logic are original MIT material. The SDK uses RGB's `crates/rgb-hal/src/lib.rs::FrameIo` and `crates/rgb-target/src/lib.rs::Dmg`. The game builds on `examples/pressure-plate-rom/src/inspection.rs::inspect_fields` and the generator's `populate` function. The evidence readers use `tools/game_inspection.py::read_state`, `tools/frame_png.py::read_inspection` and the frame protocol of `pocket/session/src/bin/rgb-pocket.rs::run`. These are RGB sources at d4ad4adda14c58824d7500714ec0b23e0a685b05, SPDX MIT.

The host decoder reuses png 0.18.1, MIT OR Apache-2.0. PyBoy 2.9.0 is installed separately, LGPL-3.0-only. The pinned Rust-GB runtime and packager at 1f4c0856e13ec4d71f801899e0c64f78cd94e924 retain the [MIT notice](../../../LICENSES/Rust-GB-MIT.txt). No upstream emulator or game logic was translated. Keep ROMs and installer archives local pending the [startup header rights and notice review](../../../THIRD_PARTY_NOTICES.md). No blog post or binary release has been published.

## 2026-12-25 05:06 UTC · A controlled repeat

The installed Mac command generated a new game in a path with spaces. Its production and inspection hashes, eight inspection PNGs, per-step measurements and Pocket output matched the reviewed build. The previous CLI remains available for rollback. The local game list was identical before and after switching the command.

To check the early performance observation, we measured the same 112-tick pickup leg in three temporary copies of the code, using one freshly generated project. The unmodified smoke test revealed a one-pixel drift in the uncached builds on entering the crypt. We kept that failure in the [results](pickup.json). The separate experiment holds input long enough to finish the pickup even in the slowest variant. All three acquired the key without a hit.

| Drawing strategy | Ticks without inspection | Adjacent repeated update IDs | Final x |
| --- | ---: | ---: | ---: |
| Redraw the whole map, rewrite both sprites | 14 | 0 | 19 |
| Change two tiles, rewrite both sprites | 0 | 1 | 9 |
| Change two tiles, cache sprite writes | 0 | 0 | 8 |

The 11 held frames in the initial log were observed on an earlier build, before inspection suspension was added. The controlled repeat records unavailability and repeated IDs separately. Neither number is a count of lost physical display frames. [Experiment](pickup.py) · [Results and variant hashes](pickup.json)

```sh
CARGO_NET_OFFLINE=true ~/.local/share/rgb/sm83/emulator/bin/python -B docs/journal/P13/pickup.py > target/pickup.json
cmp target/pickup.json docs/journal/P13/pickup.json
```

## 2026-12-25 05:09 UTC · A second trip through the arch

A [15-step return trip](return-trip.json) left the vault after the key had been consumed. The hall still reported an unlocked vault and no key. Re-entering matched the original vault picture pixel for pixel. Run `rgb test "$root/docs/journal/P13/return-trip.json"` from the generated game using the checkout path set above.

The [pilot index](../../../PILOT.md#game-development-after-p06) now links the existing P07–P12 progress logs and run records alongside P13. Rebuilding the original pilot effort JSON produced the same bytes. This task has a measured wall interval. Detailed token usage, active time and queue time were unavailable.

## 2026-12-25 05:12 UTC · Local verification complete

The [run record](run.json) covers 30 minutes 50 seconds through local verification of implementation `6e307aa`. The wall interval includes parallel work and waiting. [Usage availability](token-usage.json)

Both installed packages produced identical cartridge hashes for all four templates. Top-down, Blank and Platformer matched the prior release. The final Linux run used a disposable offline Debian container with the pinned compiler, cached dependencies and PyBoy. The headless Pocket replay also matched on both hosts. This check exercises the core used by the Mac player. No interactive GUI or device checks are claimed.

Formatting, lint, the SDK and ROM tool tests, the host suite, starter and live-screen verification, SM83 target checks, ROM parity and the Pocket baseline passed. The original pilot subtotal was unchanged. Independent QA and architecture findings were addressed above. Hosted CI, integration and physical verification remain pending. The [blog draft](BLOG.md) is ready for editorial review.
