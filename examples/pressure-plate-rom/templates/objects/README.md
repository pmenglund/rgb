# Objects

Walk east to the door and press A to travel between Dock and Intake. Select saves the game. B skips a message or resets the room.

In RGB Studio, open Objects, choose Items and add a Pickup named Power Cell. Choose Cell and Lamp 1, enter POWER CELL and place it at (6, 9) in each room. Select the Intake cell, override its message with BACKUP CELL and edit the shared default. Stand on each cell and press A to compare the messages. The two cells share the same lamp.

Save and run `rgb build`, `rgb test --rules` and `rgb test --compare`. Update the smoke route if you add a gate. Edit interactions in src/rules.rs. Keep the linked assets/studio.json and the bundled compiler together. Use a current RGB Studio for editing.

## Compose and connect audio

Choose **Sounds → + → New Sound**. Insert a note, drag its edge for duration, add a rest and another note, then press **Play**. Choose **Listen in room** for accompaniment. Effects can borrow one of the four hardware channels at a time. A rest releases that channel and a cut mutes it. Priority decides which effect wins. Equal priorities favor the object, then arrival, then departure.

Choose **Music → + → New Song**. Select a channel, draw notes on the roll or switch to the tracker. Drag an edge to resize a note, drag its body to move it or Option-drag to copy. In the tracker use A through K for notes, minus for cut and Shift with the arrow keys for a range. An empty cell sustains the last note. **Add** repeats or copies patterns. **Make unique** separates just this occurrence. Set **Loop here** on the order that should play after the end. Tempo is measured in 64 Hz ticks per row.

Choose a room and set **On Enter** to play the song. Give two rooms the same track to keep it playing across the door. **Restart** starts over. **Continue** carries ongoing music, so the first room starts quietly with this setting. On Leave can play a sound. An explicit door music action takes precedence over the destination. A one-shot returns to the destination's base track when it finishes.

Bind a sound or song under **Interact → Success** or **Locked** on a definition. Select an individual placement to override either field. **Inherit** removes that exception. **Silent** and **Continue** suppress a shared sound or music command. For sentries use **Collision → Hit Player**. In **Play & Inspect**, pause and open the capture in Studio to see where the last sound came from.

Keep `assets/audio.json` with the world. The compiler regenerates `assets/audio.bin` and checks the combined 16 KiB world bank. Empty sounds and songs can be saved until assigned. Each song has up to 64 orders and 65,536 ticks. Save games retain the room and game state. Music starts from that room's beginning on restore and its arrival sound is skipped.
