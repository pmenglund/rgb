# P08 · Developer setup and toolchain discovery

2026-12-25 00:55:59 UTC. Starting at c41305e, make the installed RGB command and checkout diagnose and prepare the pinned SM83 tools. The multicart discovery logic should also serve new standalone games and target tasks without shell exports. Verify ordinary host Rust still runs Pocket, USB checks remain separately available and no connected device is required for development. Test repeated setup, offline errors, mismatched tools and real builds.

01:00 UTC. The first offline setup found the existing compiler, packager and PyBoy environment. Arcade's standalone manifest did not match the generated workspace lock, so setup now fetches the three locked game inputs that cover all Arcade dependencies. The next run built Pocket with Xcode and installed it in the user tool directory. A repeat reused it.

01:02 UTC. Pressure Plate, Lantern Room and the independent replays worked from a host shell. Raven's artwork hit the older system Python. Target setup now selects an artwork interpreter separately from the player. Both Raven and the full Arcade cartridge then built from the same shell.

01:06 UTC. Foundation, starter, live screen and target checks passed. The plain starter reproduced the original cartridge. The inspected one opened in the managed Pocket app without shell exports. The host compiler was unchanged. A fixture tested fresh setup, failed download recovery and pinned input selection without fetching a new compiler.

01:11 UTC. QA identified two gaps in the Python checks. Doctor now requires a compatible artwork interpreter and verifies the four pinned PyBoy package versions. Security review led to directory permission checks and a separate local hash record for managed tools. Initial setup still requires trusted sources. All ten developer tests, the full workspace and target checks passed again. Backed up the old CLI and verified the installed replacement from outside the checkout. Linux and hosted CI remain pending. [Run details](run.json)
