# Reading the game screen

On macOS, `./play` opens RGB Pocket. Use the attached Pocket MCP observer. If it is missing, ask the author to use **Game → Copy Session Path** and attach the observer as described in RGB’s `pocket/mcp/README.md`. Reading the game requires no control grant. Use `capture`, read `screen` and the `game` object with `get_object` on the same capture, then `release_capture`.

On Linux or with `./play --pyboy`, run `./tools/rgb-emulator --screen` from this project. Open the returned PNG on each request. For state questions use `./tools/rgb-emulator --inspect` and open the saved PNG named in that response.

Use `./play --inspect` for live state. Wait for the map to finish loading before comparing the engineer and sentries with the game object. Room IDs are the permanent `id` values in `assets/studio.json`.

Use `"$RGB_CLI"` when set. Otherwise use the installed native `rgb` command. If the shell finds an older installation, check the executable and PATH with the native command’s `doctor`. New launchers also support `./play --test --rules`. Run `rgb test --rules` for door consistency and optional `tests/rules/expectations.json` assertions. Run `rgb test` for deterministic playthroughs. Inspect PNGs under `target/tests/smoke`. Keep accepted references separate from generated captures. Never replace a reference to hide an unexpected change.
