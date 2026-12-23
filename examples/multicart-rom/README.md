# RGB Arcade

RGB Arcade combines two or three RGB games in one 512 KiB Game Boy Color image. Choose from `lost-raven`, `pressure-plate` and `lantern-room`. The menu follows the order you give on the command line.

## Build and play

Follow the [T01 setup](../../docs/journal/T01/BUILD.md) with `BUILD="$HOME/.local/share/rgb/sm83"` to use these commands from a normal host shell. An active pinned compiler on PATH takes precedence. The multicart scripts select the tools only for their own subprocesses. Run commands at the repository root. Prepare Cargo's cache once if the example dependencies are missing.

```sh
cargo fetch --locked --manifest-path examples/multicart-rom/Cargo.toml
cargo xtask multicart lost-raven pressure-plate lantern-room
shasum -a 256 target/multicart/rgb-multicart.gbc
```

Compare the printed digest with `rom_sha256` in `target/multicart/manifest.json`. The manifest records game order, tool revisions, input hashes, section addresses and scene hashes. The sibling ELF contains the linked symbols. The verifier checks both file hashes under a shared lock. Compare the **ROM** hash across machines. Generated symbol names can differ between compiler hosts, which changes the ELF hash in the manifest. A later successful build replaces these three local files. To keep separate builds, set `RGB_MULTICART_OUT` to a different directory for each one.

On macOS, build and launch with Xcode from a normal host shell.

```sh
cargo xtask multicart --play lost-raven pressure-plate lantern-room
cargo xtask multicart --play --inspect --save lost-raven pressure-plate lantern-room
```

Omit `--play` to build on either supported host. The default is a RAM-less cartridge. Optional features select their own output directory.

| Flags | Directory | Contents |
| --- | --- | --- |
| None | `target/multicart` | ROM, ELF and manifest |
| `--inspect` | `target/multicart/inspect` | Also includes the matching inspection descriptor |
| `--save` | `target/multicart/save` | 8 KiB battery RAM |
| `--inspect --save` | `target/multicart/inspect-save` | Both features |

`RGB_MULTICART_OUT` overrides the entire destination. Each `--play` opens its own verified copy under `target/multicart/launch` so simultaneous builds cannot replace the image being opened. To reopen an existing image use `cargo xtask pocket target/multicart/inspect-save/rgb-multicart.gbc`. Keep its sibling `rgb-multicart.inspect.json` with the cartridge.

| Action | Cartridge | RGB Pocket |
| --- | --- | --- |
| Choose a row | Up or Down | ↑ or ↓ |
| Launch or resume | Press and release A or Start | X or Return |
| Return to row one | Hold Select + Start for 30 input samples, release both | Hold Space + Return for about half a second, release both |
| Request New Game | B | Z |
| Confirm or cancel replacement | A or B | X or Z |

The cursor wraps and moves once per press. For the return shortcut press Select first or press both together. Start alone pauses Raven during play. Additional buttons cancel the shortcut. A full reset also returns to the menu.

Use any two or three unique IDs. For example, `cargo xtask multicart lantern-room pressure-plate` builds the rooms only. The launcher links source for the supported games into one CGB-only MBC5 image. Arbitrary ROM imports are unsupported.

## What gets saved

A blank title starts immediately. When progress exists, choose Resume or New Game. Cancel returns to the menu with progress intact. If the cartridge reports an unreadable save or a newer format, A starts a read-only session and B goes back. A failed write is reported on the next return. Save profiles need a compatible battery cartridge or emulator.

* **Pressure Plate** starts at (6, 8) with the doorway already open after you have stepped on the switch.
* **Lantern Room** keeps the completed light once the script stops. A running script starts over from the safe, unlit room.
* **The Lost Raven** keeps the realm, checkpoint, runes, lives, continue status and ending. A resume rebuilds a playable state at the entrance or checkpoint. A completed game resumes at Credits.

The three stable game IDs own separate 128-byte regions starting at offsets 0, 128 and 256. Each contains two 64-byte records. Bytes 0–3 are `RG`, version 1 and the ID. Bytes 4–7 hold a wrapping little-endian generation and byte 8 holds the payload length. Bytes 9–58 hold the zero-padded payload. Bytes 59–62 hold the little-endian CRC-32/ISO-HDLC of bytes 0–58. Byte 63 changes to `0xA5` only after readback. The old slot survives an interrupted replacement. A zero-length payload records a confirmed new game. Pocket keeps a separate private file for each exact ROM digest. Reordering the collection or switching profiles can change that digest. See [Pocket save and replay instructions](../../apps/RGBPocket/README.md).

## Read the picture and game state together

In Pocket choose **Game → Copy Session Path**. Connect the [local MCP server](../../pocket/mcp/README.md) with `--observe`. Pin a completed frame with `capture`, call `screen` and `get_object` with the same capture ID, and release it. Only use available publications. Inactive objects are cleared. Do not interpret their zeroes as measurements.

| Object | Meaning |
| --- | --- |
| `arcade` | `selected_index` is zero based. `selected_game` and `active_game` use 0 for none, 1 for Raven, 2 for Plate and 3 for Lantern. `phase` is 0 for menu, 1 for play and 2 for a save prompt. |
| `plate` | Tile coordinates, `on_switch` and the persistent `door_open` latch. The switch is at (7, 9) and the doorway is at (9, 8). |
| `lantern` | Tile coordinates, light level 0–2 and `script_active`. |
| `raven` | Realm, room, pixel coordinates, grounded and glide flags, hearts, lives, checkpoint, rune mask and score. Score counts the set bits in the mask. Modes 0–7 mean Title, Quest, Play, Pause, Victory, Over, End and Credits in order. |

The 59-byte version 2 region stages a complete slot before the selector changes during VBlank. [The field declaration](inspect-fields.json) generates the Rust writer with `python3 -B tools/arcade-fields.py`. The packer binds the descriptor to the final ROM.

## Verify a build

The verifier finds the PyBoy environment in the same installation. Set `RGB_EMULATOR_PYTHON` to select a different pinned PyBoy 2.9.0 interpreter. Both commands below create a fresh three-game candidate. A passing verification installs that candidate in the output directory. Use a separate output directory to keep another order.

```sh
sh tools/verify-multicart.sh --smoke
cargo xtask verify-multicart
```

The smoke test checks the menu, the first Raven room transition, all 20 Pressure Plate checkpoints and 66 Lantern frames in PyBoy and the Pocket core. After each Pocket replay the verifier resets the same machine, launches another game and plays it. The full verifier covers all six directed game changes, builds all 12 orders, compares independent builds byte for byte and replays all four Raven routes against fresh standalone pictures. It checks the bank register, stack, interrupts, music, input timing and deliberate faults. Run `cargo xtask verify-lost-raven verify-pressure-plate verify-demo verify-starter` alongside this for the standalone controls and the Lantern C comparison.

The command prints its private evidence directory under `target/multicart/verification/`. Inspect `summary.json` for successful runs. On a failed replay, use `failure.json`, `failed.png` when available and the ROM in the run directory. The `wrong-dispatch` and `missing-door` subdirectories contain expected failures from disposable controls. The PR workflow builds the canonical order offline with the target compiler. A separate offline host container runs the smoke checks against that same image using the prepared wheels. Private CI retains a workflow-generated smoke result and cartridge digest for 14 days. Raw files stay in the disposable job. Full matrix testing remains a local gate.

### Offline feature checks

Run from a host shell with the pinned tools and locked Cargo dependencies cached.

```sh
cargo xtask verify-multicart-inspect
cargo xtask verify-multicart-play --door
cargo xtask verify-multicart-play --raven
cargo xtask verify-multicart-return
cargo xtask verify-multicart-saves
python3 -B tools/test-arcade-matrix.py
```

The inspection check exercises all orders, both MCP transports and a combined save-and-resume run. The door check builds three disposable variants, compares the exact doorway pixels with the latch and replays each trace. The Raven check runs a simulated controller through the opening room, rejects a modified replay and verifies the four regression routes. Set `RGB_ARCADE_PLAY_SAVE=1` on either play check to test the combined profile. The matrix builds all 48 combinations twice. Each command writes a fresh private evidence directory. The offline CI job runs canonical plain and combined smoke checks in isolated containers.

To test the live grader locally, run `python3 -B tools/pocket/test-arcade-live.py /path/to/door-run` with the host Python that has `jsonschema` installed. Use a fresh evidence directory printed by the door check. A scripted client talks to the restricted MCP process, verifies the three diagnoses and replays them. This test needs no API key or network.

Real model play has a separate opt-in [trusted runner](../../tools/pocket/arcade_live.py). It requires an approved model budget, explicit limits and `RGB_ARCADE_LIVE_APPROVED=1`. Supply the proxy credential through private standard input from a trusted secret source. Keep it out of arguments, environment variables, logs and evidence. The test client only receives `act` and `view`. A successful recorded route alone does not establish an autonomous win. Hardware validation also has a separate [manual checklist](../../compatibility/rgb-pocket/HARDWARE.md).

## Cartridge layout

- Bank 0 holds the startup code, interrupt vectors, Lantern script and Raven transfer routine. The rest of the program can span banks 0 and 1. Each transfer temporarily replaces bank 1, runs with interrupts disabled and restores bank 1 before returning.
- Banks 2–31 hold 60 Raven views of 8 KiB each. Builds without Raven leave the region filled with `0xFF`. The packer checks the art against the original standalone digest and the transfer code against the inspected instructions. Review changed code with `llvm-objdump -d --disassemble-symbols=_transfer` before changing a pin.
- Static allocations must end by `0xC800`. Raven uses `0xC800` for sprite copies, `0xC900` for state, `0xC920` for the crest color and `0xCA00` for the title prompt. The panic marker is at `0xC9FF`. The stack grows down from `0xE000`. The Pocket probe checks every instruction against the end of the prompt at `0xCA14`.
- The menu owns the display and buttons until launch. It turns the display off during vertical blank, clears sprite and color attributes and restores the four neutral background shades. Only the chosen game then uses the registers. Both room games use the DMG-compatible registers with VRAM bank 0 in CGB mode.

Keep builds and captures private under the [publication rules](../../docs/PUBLICATION.md). Emulator checks do not establish compatibility with any physical cartridge. No flashing step is included. See the [implementation plan and journals](../../docs/initiatives/multicart/phase-2.md) for evidence and hardware follow-up.
