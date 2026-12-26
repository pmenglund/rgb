# Chromatic cartridge tools

Experimental support for a single macOS Chromatic Player 01 and the Codex 4 MiB ISSI IS29GL032 cartridge with 32 KiB of save memory. Probe, backup, flash and verification have run on one physical unit. Save restoration has been tested in simulation. Use only your own approved hardware and games. Keep backups private.

## Load a game from the terminal

Run `tools/rgb install` from the checkout or verified source archive. For a previous managed installation, use `tools/rgb install --upgrade`. Use `~/.local/bin/rgb` wherever the examples use `rgb` if needed. The Rust cartridge commands still await physical verification. The original Python implementation remains available in a checkout as `tools/rgb-legacy`.

```sh
rgb load
rgb load ~/Downloads/ROMs --dry-run
rgb list
rgb load starforge --dry-run
rgb load starforge
rgb load "games/My Game.gbc"
```

Inside a game created with `rgb new`, `rgb load` defaults to the cartridge saved by `rgb build`. For projects with `rgb.toml`, it checks the settings and the saved ROM against `target/cartridge/build.json`. It never builds or starts the project. Rebuild after edits, then use `rgb load --dry-run` to preview the production copy offline. A game name or path overrides this default.

Outside a game, run `rgb load` to browse the checkout’s `games/` folder (the standalone installer uses `~/RGB Games` or `RGB_GAMES_DIR`), or `rgb load "/path/to/My Games"` to browse another directory. The picker shows regular `.gb` and `.gbc` files directly in that folder. It skips symlinks and subdirectories. Type to narrow the list, use Up/Down or Page Up/Page Down to move, and press Enter to preview the selected game. Backspace edits the filter, Ctrl-U clears it, and Esc cancels. Small or basic terminals show a numbered list instead. Press Return on an empty answer to cancel there.

Selecting a file does not authorize a write. You still get the confirmation below. Add `--dry-run` to stop at the preview. Both menus need a terminal. For scripts, pass a specific ROM path.

Short names search this checkout's `games/` folder without regard to case. Give an explicit path if several games have the same name. Relative paths are based on the caller's directory. A filename with its extension checks the current directory first. The launcher follows this checkout, so update the link if you move it.

`rgb load` shows the selected file, size, mapper, declared RAM, SHA-256 and backup destination. Enter Y to replace the cartridge. Press Return to cancel. By default, RGB checks that the file still matches the preview, saves a verified backup to a new timestamped directory under `~/RGB Backups/`, then writes and verifies the game. To choose another destination, use `--backup` with a new directory. Keep USB and power connected until the operation finishes. A game can overwrite the previous game's save on startup.

To skip the backup for a single load, run `rgb load games --no-backup`. You can also use a game name, a file, or the default picker. Add `--dry-run` to preview your selection offline. You still need to confirm the write. **No recovery copy of the current game or save will be created.** An interrupted write can leave the cartridge unbootable, and the next game can overwrite the save.

RGB still checks the selected file against its preview, reads the save and untouched sectors into memory, and verifies the full cartridge after writing. The flag conflicts with `--backup` and applies only to `load`. Both `flash --apply` and `restore-save --apply` still require a backup directory.

The interactive command refuses piped confirmation. For scripts, use `rgb flash` with the explicit options below. For cartridge diagnostics use `rgb doctor --hardware` or `cargo xtask chromatic doctor`. Plain `rgb doctor` checks [game development tools](../../README.md#set-up-game-development). The other cartridge subcommands work directly after `rgb`.

## Setup

Use Python 3.9 or newer. Install [openFPGALoader](https://formulae.brew.sh/formula/openfpgaloader) with `brew install openfpgaloader`. Open Cart Clinic in ModRetro's official updater to populate its temporary image cache, then close the updater. If needed set `RGB_CART_CLINIC` to your own extracted `cart_clinic_260820.fs`. RGB accepts the v1.2 image fingerprint recorded during D03. Obtain the image from ModRetro. Matching this fingerprint alone does not authenticate its origin.

Connect one powered-on Chromatic directly by USB-C. Finish playing, use stable power and close other USB tools. These first two commands leave play uninterrupted.

```sh
cargo xtask chromatic doctor
cargo xtask chromatic flash target/multicart/rgb-multicart.gbc
```

The first command checks the adapter, serial port, loader and cached image. The second validates the local ROM and prints the SHA-256 required to write it. Previews also run on Linux without USB software. Use `cargo xtask chromatic --help` for the command list.

## First hardware test and backup

Every live session interrupts the game. The screen may go dark while RGB temporarily configures the FPGA's SRAM. It requests a reset on exit, including most failures. A crash or disconnect can require a power cycle. USB enumeration alone cannot confirm that a game booted.

```sh
cargo xtask chromatic probe
cargo xtask chromatic backup "$HOME/Codex-original"
cargo xtask chromatic verify "$HOME/Codex-original/game.gbc"
```

Stop on an unexpected chip, header or failed verification. Probe checks an echo, the flash ID and two reads of the cartridge header. Backup compares two complete reads, saves physical.bin and save.sav, and writes backup.json with SHA-256 digests. A supported image with valid checksums also gets a reusable game.gbc. Verify compares every byte of the supplied game. Store backups outside Cargo's target directory so that cleaning the build cannot remove them.

## Write and recover

Only run a live write after the owner has approved the specific cartridge and file. Check the preview, then repeat the same command with `--apply` followed by the full input SHA-256 and `--backup` followed by a new directory in an existing folder. For example, after reviewing the preview above, replace the placeholder before running this command.

```sh
cargo xtask chromatic flash target/multicart/rgb-multicart.gbc \
  --apply REVIEWED_ROM_SHA256 --backup "$HOME/Codex-before-arcade"
```

Use regular files for ROMs, saves, backup manifests and the Cart Clinic image. RGB rejects symlinks at the file itself. It verifies a complete backup and rechecks the cartridge header and save before writing. It supports 32 KiB ROM-only games and MBC5 images up to 4 MiB with 0, 8 or 32 KiB of RAM. The mapper and declared RAM must agree. ROM-only and MBC5 types without RAM require zero RAM. MBC5 types with RAM require 8 or 32 KiB. Both ROM checksums must match. It checks all 64 KiB of each erased sector before programming, fills unused bytes in the last sector with FF and leaves later sectors untouched. After a write it rechecks the flash ID and header, then compares the full physical ROM and save before resetting. A matching chip ID cannot uniquely identify a particular cartridge. Successful readback verifies storage only. Check gameplay and save persistence separately. The newly booted game can modify the old save immediately. Retain that backup even after a successful flash.

To recover, first preview and flash the saved game.gbc using the same procedure and a fresh backup location. Then preview the save restoration.

```sh
cargo xtask chromatic restore-save "$HOME/Codex-original/save.sav" \
  --rom "$HOME/Codex-original/game.gbc"
```

Repeat with `--apply REVIEWED_SAVE_SHA256 --backup "$HOME/Codex-before-restore"`. Restoration writes and verifies each of the four save banks in order. A failed bank stops the operation, and earlier banks may already have changed. RGB checks the installed game against the supplied ROM and validates the adjacent backup.json when present. A raw 32 KiB save without metadata requires independent confirmation of its origin. Smaller emulator saves are unsupported.

Flash writes cannot be atomic. If interrupted, preserve the last known good backup. On an erase timeout, RGB requests a flash reset. Even if acknowledged, wait for the operation to exit, power-cycle the Chromatic and run the probe again before attempting recovery. Once the device is stable, probe again and reinstall a verified homebrew ROM before restoring its matching save. An invalid original image may have only a raw physical dump. Never pass physical.bin off as a validated game.

## Offline checks

`python3 -B tools/chromatic/test_chromatic.py` runs synthetic bus and session tests. `cargo xtask verify` includes these checks and never invokes a hardware session. See [protocol provenance](../../THIRD_PARTY_NOTICES.md#chromatic-usb-cartridge-tooling).
