# D05 · RGB command

2026-12-24 20:33:58 UTC. Provide a short command on the owner's PATH for listing and loading local games. Reuse D04's validated bytes, full backup and readback checks. Check offline operation, cancellation and a simulated install from outside the workspace. No live cartridge write for this task.

A symlinked launcher from outside the checkout found 33 local ROMs. The Starforge and Super Mario Bros. previews resolved the expected digests. Pressing Return cancelled an Ember Escape prompt without opening the device. Passive discovery identified the connected Mac USB adapter, player and loader. The synthetic install backed up and verified both the game and its save. A changed file between preview and confirmation was rejected. All 17 host tests passed with both Python 3.9 and 3.14.

The full local verification suite passed. Independent QA found no blockers and recommended exercising contention for the backup destination. The cancellation and checksum regression test now also confirms that a backup directory claimed during confirmation prevents device access. The final 17 tests passed again in the working checkout. The command installed as a link in the existing user bin directory resolved all 33 names, with checksums valid for every game, and worked outside the repository. No live cartridge write was performed. [Run record](run.json)
