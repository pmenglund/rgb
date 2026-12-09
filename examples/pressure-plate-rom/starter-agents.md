# Reading the game screen

When the author asks what is on screen, run `./tools/rgb-emulator --screen` from this project. Open the returned PNG with your image viewer on each request. If the launcher reports that the session is closed, tell the author they can start it with `./play`.

For questions about inventory, player position, the door latch, other author-declared values, or a discrepancy with the display, use `./tools/rgb-emulator --inspect`. Read the returned state and open the saved PNG named in the same response. The door is the opening in the dividing wall (by default tile 9, 8). Distinguish the game’s `door_open` flag from the doorway’s visible appearance. If inspection is unavailable in a running game, tell the author to restart with `./play --inspect`.
