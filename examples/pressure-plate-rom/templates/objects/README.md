# Objects

Walk east to the door and press A to travel between Dock and Intake. Select saves the game. B skips a message or resets the room.

In RGB Studio, open Objects, choose Items and add a Pickup named Power Cell. Choose Cell and Lamp 1, enter POWER CELL and place it at (6, 9) in each room. Select the Intake cell, override its message with BACKUP CELL and edit the shared default. Stand on each cell and press A to compare the messages. The two cells share the same lamp.

Save and run `rgb build`, `rgb test --rules` and `rgb test --compare`. Update the smoke route if you add a gate. Edit interactions in src/rules.rs. Keep the linked assets/studio.json and the bundled compiler together. Use a current RGB Studio for editing.
