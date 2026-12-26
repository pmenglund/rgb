# What happened when Beacon Shift outgrew one bank

**A working ROM caught an emulator assumption.** The first 64 KiB build played all 214 steps in PyBoy. RGB Pocket stopped before the first picture. Its loader accepted a battery-backed monochrome game only at 32 KiB. Adding the profile let the team replay the same inputs and compare the same screens. The production game now uses 7,696 of the fixed bank’s 16,384 bytes. The largest test world fits 24 rooms and 128 pages into another 14,835 bytes.

**A save needs a room identity.** In the small dungeon the editor can list rooms in a different order without changing the cartridge. The lighthouse goes further. It stores a permanent ID in a spare byte of each room record. A test loads an older checkpoint with its player inside a new wall. The player resumes at the deck entrance with the same lamps and hit count. The original slot survives the upgrade.

**A quiet screen hides the cost of travel.** Sampling the dock at rest showed one sprite and a normal 70,224-cycle interval. Replaying the route showed three sprites at the busiest point and 226 ticks without a new picture during 2,982 ticks. Room loading turns off the LCD. The new report makes that time visible and lets a game author choose a limit. These are emulator measurements. No physical cartridge was used.

For publication, use the recorded figures and redraw diagrams from the bank sizes. Keep game archives, ROMs, battery images and local paths private. Review header logo rights before distributing a game.
