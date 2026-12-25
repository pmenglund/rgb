# The frame we lost picking up a key

The first time I added a high score to Ember Vault, the hero missed a floor tile by one pixel. The game still looked right. A test that held Left for 88 frames put the hero at x=30. The old route expected x=29.

The key had nothing to do with scoring. Picking it up changed the inventory, and that triggered a redraw of nine cells reserved for the score. The score was hidden. Restoring those cells anyway had cost the game a frame. Now the game restores them when you release B. The same walkthrough passes with the same pictures.

## A map you can play

![The crypt in the RGB editor, with the bat and key selected as editable objects](editor.png)

The crypt fits on a grid of 20 by 18 cells. Click the bat to choose where its patrol begins. Move the key across the aisle and you change how long the player spends in danger. Save the room with `rgb dev` running and the player restarts with your changes.

To check this worked all the way through, I moved the hero one cell left in a browser and built the cartridge. The test asked the game where the hero was. It reported 64 pixels from the left edge, down from 72.

## A second chance

Select saves your position and inventory. The game alternates between two ten-byte records. It marks a record complete only after writing its data and checksum. I saved with the key, won the game, then flipped one bit in the newer save. On the next boot the earlier hero was back in the crypt, still holding the key.

The win sound, the shorter pickup chirp and the low buzz of a collision all come from one pulse channel. The Game Boy handles the fade while the player keeps moving. We checked the audio samples in emulation. A physical cartridge test is still pending.

## Sharing the game

The source package lets another developer build the game locally. It includes the map, artwork, generator source and notices. Setup assembles the pinned toolchain on the receiving computer. Keeping the cartridge and packager out of the download leaves the startup logo out too.
