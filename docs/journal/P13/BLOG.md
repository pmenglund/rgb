# What the key cost us

In [P06](../P06/PROGRESS.md), a Rust field could tell us the player had picked up a key. In Ember Vault we gave the key a job. Carry it out of a crypt, past a moving bat and back to a locked door in another room.

| Enter the hall | Pick up the key | Return to the hall |
| --- | --- | --- |
| ![A locked arch stands on the east side](hall.png) | ![The key moves to the upper right of the crypt](pickup.png) | ![The player returns with the key and the eastern arch opens](return.png) |

The first version rebuilt the whole room to remove the key, even though only two background cells had changed. We [repeated the pickup](pickup.json) with three versions of the drawing code. Each got the same 112 ticks to walk left. Each picked up the key without a hit.

| What changed on screen | What the replay recorded | Where the hero finished |
| --- | --- | ---: |
| Reload the room, rewrite both sprites | 14 ticks without a published picture | x = 19 |
| Redraw two tiles, rewrite both sprites | One repeated update | x = 9 |
| Redraw two tiles, write only changed sprite bytes | A new update on every tick | x = 8 |

The last version kept a 160-byte copy of sprite memory. It reached the west wall while the version that repainted the whole room was still eleven pixels away.

That small experiment shaped the Rust API. A room load replaces the background with the display off. A tile edit changes one square. The hero and bat use separate hardware sprite slots, so they can cross the floor one pixel at a time without repainting it.

| Cross the aisle | Open the chest | Deliberately compare the wrong room |
| --- | --- | --- |
| ![Hero walking off the grid while the bat patrols](walk.png) | ![The open chest and victory message](win.png) | ![The red pixels mark differences between hall and vault](diff.png) |

We also wanted a test that would notice a broken drawing routine even if the game rules were correct. We told the test to expect the hall's room number and the vault's picture. The number passed. The image failed on 3,524 of 23,040 pixels. The first difference was at (18, 25).

The first test for a locked gate passed too easily. The hero stayed in the hall but stood inside the bars. After review, the gate stopped the hero eight pixels earlier. That shortened the return walk by eight frames. We added a [picture of the collision](locked.png) and kept the other seven reference images unchanged.

One surprise came from playing back the inputs. PyBoy counted time while the display was off. RGB Pocket stepped from one finished picture to the next. Feeding both the same frame counts missed the chest in Pocket. We kept the original PyBoy test and wrote a separate Pocket route. On that route the production and inspection cartridges produced identical sequences of 994 pictures after startup.

The production build used 7,199 bytes of its 32 KiB cartridge. These are emulator results. Physical cartridge testing is still ahead.

[Play the dungeon](../../../examples/pressure-plate-rom/templates/dungeon/README.md) · [Reproduce the measurements](PROGRESS.md#reproduce-the-measurements) · [Frame records](observation.json) · [Pocket comparison](pocket.json)
