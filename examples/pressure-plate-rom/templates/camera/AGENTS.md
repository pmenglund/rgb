# Reading the game screen

On macOS, `./play` opens RGB Pocket. Use the attached Pocket MCP observer. If it is missing, ask the author to use **Game → Copy Session Path** and attach the observer as described in RGB’s `pocket/mcp/README.md`. Reading the game requires no control grant. Use `capture`, read `screen` and the `game` object with `get_object` on the same capture, then `release_capture`.

On Linux or with `./play --pyboy`, run `./tools/rgb-emulator --screen` from this project. Open the returned PNG on each request. For state questions use `./tools/rgb-emulator --inspect` and open the saved PNG named in that response.

Use `rgb test` to replay walks. Compare the player and camera coordinates in each capture with the picture. The player's top left is at (player_x − camera_x, player_y − camera_y). Near a world edge the camera stops while the player keeps moving.
