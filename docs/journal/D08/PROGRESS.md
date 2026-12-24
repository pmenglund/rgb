# D08 · Optional backups for rgb load

2026-12-24 21:07:03 UTC. Add an explicit per-load option to skip creating a backup. Preserve the default, confirmation, input and device checks, and verification. Test with the D07 synthetic cartridge and both Python versions. A comparison of untouched sectors and the save in memory should allow verification without persisting a backup. No live hardware access.

The opt-out is limited to confirmed interactive loads. Both low-level write commands still require backup destinations. The CLI checks the save twice before writing and compares every ROM and save byte after writing. It reads only untouched ROM sectors before a load without a backup. Full-capacity images need no pre-write ROM sector reads.

The 55 host tests passed on two Python versions. The terminal picker, cancellation, both preview modes and the packaged executable were checked offline. Independent QA found no blockers. Hardware timing, gameplay and recovery remain untested for this change.

The local Apple Silicon executable includes Python and the RGB command modules. A build-time hook preserves game lookup in this checkout. The package excludes the unrelated PyUSB hooks because RGB has its own usb.py. The binary replaces the original launcher symlink and requires rebuilding after source changes. The checkout's tools/rgb script remains available. Keep local game data, firmware, paths and the personalized executable out of published artifacts. See [run details](run.json).
