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

On macOS, switch to the [RGB Pocket host shell](../../apps/RGBPocket/README.md) and run

```sh
cargo xtask pocket target/multicart/rgb-multicart.gbc
```

| Action | On the cartridge | In RGB Pocket |
| --- | --- | --- |
| Choose a row | Up or Down | ↑ or ↓ |
| Launch | Press and release A or Start | Press and release X or Return |
| Back to the menu | Reset or power cycle | Reopen the cartridge |

The cursor wraps. Holding a direction moves once. Release all buttons between actions. Mixed inputs are ignored. If you choose Raven with Start, press Start again at its title. Reopening starts a fresh session. There is no in-game launcher shortcut or save RAM.

For a rooms-only collection run `cargo xtask multicart lantern-room pressure-plate`. All builds use a CGB-only MBC5 header. The original two monochrome cartridges remain available separately. The launcher links these games from source and accepts only the IDs above. It does not import independent ROM files or add MCP fields.

## Verify a build

The verifier finds the PyBoy environment in the same installation. Set `RGB_EMULATOR_PYTHON` to select a different pinned PyBoy 2.9.0 interpreter. Both commands below create a fresh three-game candidate. A passing verification installs that candidate in the output directory. Use a separate output directory to keep another order.

```sh
sh tools/verify-multicart.sh --smoke
cargo xtask verify-multicart
```

The smoke test checks the menu, the first Raven room transition, all 20 Pressure Plate checkpoints and 66 Lantern frames in PyBoy and the Pocket core. After each Pocket replay the verifier resets the same machine, launches another game and plays it. The full verifier covers all six directed game changes, builds all 12 orders, compares independent builds byte for byte and replays all four Raven routes against fresh standalone pictures. It checks the bank register, stack, interrupts, music, input timing and deliberate faults. Run `cargo xtask verify-lost-raven verify-pressure-plate verify-demo verify-starter` alongside this for the standalone controls and the Lantern C comparison.

The command prints its private evidence directory under `target/multicart/verification/`. Inspect `summary.json` for successful runs. On a failed replay, use `failure.json`, `failed.png` when available and the ROM in the run directory. The `wrong-dispatch` and `missing-door` subdirectories contain expected failures from disposable controls. The PR workflow builds the canonical order offline with the target compiler. A separate offline host container runs the smoke checks against that same image using the prepared wheels. Private CI retains a workflow-generated smoke result and cartridge digest for 14 days. Raw files stay in the disposable job. Full matrix testing remains a local gate.

## Cartridge layout

- Bank 0 holds the startup code, interrupt vectors, Lantern script and Raven transfer routine. The rest of the program can span banks 0 and 1. Each transfer temporarily replaces bank 1, runs with interrupts disabled and restores bank 1 before returning.
- Banks 2–31 hold 60 Raven views of 8 KiB each. Builds without Raven leave the region filled with `0xFF`. The packer checks the art against the original standalone digest and the transfer code against the inspected instructions. Review changed code with `llvm-objdump -d --disassemble-symbols=_transfer` before changing a pin.
- Static allocations must end by `0xC800`. Raven uses `0xC800` for sprite copies, `0xC900` for state, `0xC920` for the crest color and `0xCA00` for the title prompt. The panic marker is at `0xC9FF`. The stack grows down from `0xE000`. The Pocket probe checks every instruction against the end of the prompt at `0xCA14`.
- The menu owns the display and buttons until launch. It turns the display off during vertical blank, clears sprite and color attributes and restores the four neutral background shades. Only the chosen game then uses the registers. Both room games use the DMG-compatible registers with VRAM bank 0 in CGB mode.

Keep builds and captures private under the [publication rules](../../docs/PUBLICATION.md). Emulator checks do not establish compatibility with any physical cartridge. No flashing step is included. See the [implementation plan and journals](../../docs/initiatives/multicart/plan.md) for evidence and hardware follow-up.
