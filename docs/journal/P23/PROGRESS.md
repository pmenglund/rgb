# P23 · From Studio to a playable package

2026-12-26 06:28:36 UTC · Started from P22 at bba595c. Test whether the existing Rust editor, pinned Rust-GB mapper, save slots and replay clock can support more templates, larger games, save migrations, scenario budgets and local exports. Use Ember Vault for authoring and compatibility and Beacon Shift for multi-bank scenes. Require unchanged gameplay and screenshot expectations. Keep the cartridge and publication paths offline.

06:34 UTC · Rust-GB packed the artwork and the level data in separate switched banks. PyBoy finished the 214-step route, but the Rust core rejected the new 64 KiB DMG profile before boot. Extended the loader to recognize this battery cartridge. A mapper test now changes ROM banks with RAM enabled and rejects a damaged upper bank.

06:37 UTC · The unchanged dungeon, platformer and relay scenarios passed in both emulators. Added the pixel editor to the four map-based starters. Room edits and PNG edits have separate revisions. Ember Vault pins save order independently of the room list. The relay compiler gives each deck a permanent byte ID.

06:39 UTC · The idle lighthouse used one sprite, while the route reached three. The 2,982-tick test spent 226 ticks without a completed picture. Added limits and JSON results to gameplay tests. The first local game package contained a production cartridge, a 160×144 preview and instructions. The ZIP stays out of source and public artifacts.

06:42 UTC · The Mac clean-install exercise built all five starters. Changing dungeon and platformer pixels changed their cartridges. Reordering dungeon rooms left its ROM digest unchanged. The game ZIP passed checksum verification. A replay with a zero-sprite limit failed as expected.

06:43 UTC · Filled a level bank with 24 rooms and 128 dialogue pages, 14,835 bytes total. Both emulators found the last page after taking a door to the reordered room. Loaded a v1 checkpoint on a wall in the inspected game, resumed at the room spawn and checked both RAM slots after Select.

06:46 UTC · Foundation reproduced the pinned reference ROM. The Rust suites, headless Chrome and separate PyBoy power-cycle tests passed. Started independent QA and security review and repeated the clean installation on two hosts. [Run record](run.json) · [Blog notes](BLOG.md)

06:47 UTC · Two exports of the same game matched byte for byte. Extracted a ZIP, verified all nine checksums and confirmed a third export refused to overwrite it. Independent security review found no actionable issues in the file handling, dependencies or editor boundary.

06:49 UTC · QA reproduced a Color-only startup rejection. The previous loader assumed a 512 KiB battery cartridge for Color. The smaller profiles now work with a Color startup too. Loading the game exposed a blank palette. The target initializes grayscale palette zero before drawing. PyBoy supplies the high five bits of each channel, so we applied the existing Pocket RGB555 expansion for independent Color captures. An intro checkpoint matched on both emulators. Monochrome and Color screenshots use different shades and need separate references.

06:51 UTC · Verified the entire 214-step route using the previous Studio document in the new relay starter. Legacy worlds retain their ordinal IDs. A fresh Ember Vault built and exported both DMG and Color games. The Color intro and hybrid walkthrough matched PyBoy.

06:54 UTC · The macOS and Linux source installations produced identical production SHA-256 values for all five starters and the same 2,982-tick report. The Mac run repeated with the Color correction and checked all four preview shades. QA cleared the fix on re-review. Twenty-nine additional Pocket session tests passed. The final source archive reproduced byte for byte from `7fc1c64`. Local verification and review took 1,534 seconds including overlapping work. Hosted CI awaits a PR. No hardware access, release or publication took place.
