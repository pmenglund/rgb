# Native cartridge tools

2026-12-25 06:58 UTC. Port the P15 command surface to the existing D03–D08 policies. Require matching input hashes, explicit write authorization, stable device identity, verified backups, complete readback and reset. Use synthetic bus and filesystem tests only. Keep hardware pending.

2026-12-25. Native tests exercised ROM and RAM validation, malformed packets, erase and save failures, interrupted writes, changed state, recovery files, full tail/save checks, locking, topology, serial timeout, reset errors and moved devices. All 55 independent legacy cartridge tests passed. The production preview matched SHA-256 724aeb49eaf42b47da0af87704d4563d1cb0739b2f173954d828c9f5d1aadf9f.

The macOS ioctl constant needed the platform request type. The FIFO fixture uses the system mkfifo utility because Rustix lacks mkfifoat on this host.

No physical probe, flash, save restore, device diagnosis or live FPGA reset. Original hardware and Chromatic verification remain pending.

[Run record](run.json) · [Draft and screenshots](../P15/BLOG.md) · [Provenance](../P15/PROVENANCE.md)
