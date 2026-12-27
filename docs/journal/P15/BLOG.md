# Two emulators, one walk through Ember Vault

A useful way to test a replacement command was to keep an old game exactly as it was. We built the dungeon starter with the same Rust-Z80 revision, inspection layout, room data and golden images as before. Rust now reads the active state slot from the emulated Game Boy's work RAM and pairs it with the frame the emulator completed.

The test clock matters when a room changes. The game can disable its display while rebuilding the room. The native runner gives each step a bounded number of Game Boy frame periods and allows an input-only period to finish without a new picture. Waiting indefinitely for a picture would shift the rest of the script.

The 17-step smoke test observes nine points on the way through the game and back to the hall. At each one the Rust runner compared the pixels and every published field with an independent PyBoy run. The same scripts also checked eight existing reference PNGs. The reset at the end checks the hall twice.

![The first room at frame 37](../P16/evidence/failure.png)
![The hall compared with the victory screen](../P16/evidence/diff.png)

We deliberately asked for the victory screen four frames after the first published state. The test found 3,556 changed pixels, beginning at column 18, row 25. Pink marks the changed pixels against a dimmed copy of the expected image. The [one-step reproducer](../P16/evidence/mismatch.json) lives outside the passing suite. No golden changed.

## Where the machine stops

The same CLI can stage a source or host archive, preview a cartridge and operate an emulated bus in tests. The local package trial uncovered a macOS symlink lookup bug that a build in the checkout never exercised. The new command now follows its installed link before looking for the bundle manifest.

In a [Linux Docker run](../P19/PROGRESS.md#local-linux-verification), the installed command downloaded and checked the pinned compiler, then played Ember Vault with dummy SDL2 video and audio. Two captures six frames apart showed the game clock advancing from 4 to 10. All four templates produced the same inspected ROMs as on the Mac. A visible Linux window, audible playback and a physical Chromatic still need separate checks. These are private draft notes for integration review.

[Host setup](PROGRESS.md) · [Replays](../P16/PROGRESS.md) · [Local authoring](../P17/PROGRESS.md) · [Packaging](../P18/PROGRESS.md) · [Player](../P19/PROGRESS.md) · [Cartridge](../P20/PROGRESS.md)
