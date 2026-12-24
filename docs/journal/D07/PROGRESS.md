# D07 · Loader checks

2026-12-24 20:42:34 UTC. Review ROM and save intake, loader failure handling, and regression coverage. Exercise malformed input, interrupted operations and normal verification with simulated hardware and local files. Preserve existing compatibility profiles and leave the physical cartridge unchanged.

## Scope and references

The owner clarified that other Chromatic flashing tools were the intended references. The delivered change covers the RGB Chromatic CLI, its cartridge and USB modules, file reads, documentation and host tests. Experimental emulator changes were excluded. The working hypothesis was that malformed files, media changes and I/O failures could evade happy-path tests. The checks require Python, the existing synthetic cartridge bus, and pinned archives for the repository verifier.

| Reference | Safety behavior considered | RGB checks |
| --- | --- | --- |
| [chromatic-cli](https://github.com/kingbootoshi/chromatic-cli/tree/a637538ca326df6c8f9483b46426368e5ad62c02) | Chip identification, backup, readback, temporary FPGA session | Full digest confirmation, two physical backup reads, bank and full-image verification, bounded I/O, reset handling |
| [Chromatic Flasher for macOS](https://github.com/stephentwig/modretro_gbc_flasher/blob/b9c1331cb2e8d3285b668dab997a33189ada21ba/README.md) | Wraps chromatic-cli and reports success after verification | Separate preview and confirmation. Recovery message on interrupted programming. Success waits for session cleanup |
| [DevDay cartridge tools](https://github.com/kseth/modretro/blob/78e9bebe3205072831cb4575a2caa18b0fca3532/docs/compatibility.md) | Offline header checks, chip requirements, post-write identification, separate gameplay evidence | Re-identify the supported chip and check its stable header after writing. Compare the physical ROM and all save banks |
| [ChromaticSaveDumper](https://github.com/jacobhylen/ChromaticSaveDumper/blob/e2770a4bb4fc48cab085e92d38b5387305b0ac4e/README.md) | Read-only save tool with repeat reads and reset on exit | Verify save stability again immediately before a write. Stop a restore at its first failed bank |

The comparisons use published behavior only. No external implementation was added. See the [existing protocol attribution](../../../THIRD_PARTY_NOTICES.md#chromatic-usb-cartridge-tooling) for the MIT reference and symbols. Mapper and RAM codes follow [Pan Docs, Cartridge Header](https://github.com/gbdev/pandocs/blob/728441ad545534989550d3f6c39782af43800b3b/src/The_Cartridge_Header.md). The bounded file reader follows this repository's MIT-licensed Pocket approach in pocket/session/src/local.rs, read_regular, at eb24ad7514028c7f07c76c5e44f272103f430494.

## Reproduce offline

Run from the checkout with the local reference archive directory configured for the full verifier.

```sh
python3 -B tools/chromatic/test_chromatic.py
python3.14 -B docs/journal/D07/measure.py
cargo xtask verify
```

The optional line-count script uses CPython 3.14 monitoring and its trace module. It counts the five Python implementation modules in the test process. Child processes and the launcher are excluded. It measures executed lines, not branch coverage, device compatibility or physical reliability. See [the recorded run](run.json) for counts and missed lines.

Use only an owner-approved Codex cartridge for hardware work. A matching flash ID and header cannot distinguish two identical cartridges. A failed write can leave partially changed media. Retain the verified backup. Keep game files, saves and vendor firmware private.
