# P09 · Project commands and Rust ROM tools

2026-12-25 01:14:33 UTC. Start from P08's isolated setup snapshot. Verify that an author can create, move, build, play, inspect and preview a game without shell configuration. Retain the standalone launcher, Pocket on macOS, PyBoy on Linux and the independent Python checks. Expect the Rust encoders to reproduce the existing cartridges and metadata exactly.

01:19 UTC. The installed toolchain built a disposable game in a path with spaces. Clearing CDPATH in the host tool fixed a duplicated path. The starter saves a separate production copy because cargo-gb reuses its output path during inspection. The load command only reads the production copy, and asks the author to build it if absent.

01:24 UTC. The Rust room compiler and Raven renderer reproduced the previous ROM hashes. The renderer still consumes the ledges exported by the game. Only the host workspace and standalone inspection tool use the new locked dependencies. Their licenses are recorded in [run.json](run.json). No external implementation was translated.

01:30 UTC. The target compiler and host rustdoc have different versions. The parity task now runs host tests before entering the target environment. The real Pocket observer needed local socket access outside the sandbox. With that access, the inspection suite passed. PyBoy and Pocket exercised all twelve Arcade orders. The parity test uses both room-only and inspection-plus-save builds and compares the output files against the independent Python packers.

## Reproduce

Run the following in an initialized checkout. The C comparisons also require the pinned GBVM and GBDK reference inputs. Use a host with the Pocket prerequisites for its inspection checks.

```sh
tools/rgb setup --pyboy
tools/rgb doctor --pyboy
cargo xtask verify
cargo xtask verify-starter verify-live-screen verify-target verify-demo
cargo xtask verify-rom-tools
cargo xtask verify-lost-raven verify-multicart verify-multicart-inspect
```

Keep the compiled games, executable tools, backup files and captured screens local. Publish the command list and digests only. A load preview needs no USB access. Hardware writes, hosted CI and a native Linux run remain outside the local evidence.

01:36 UTC. QA called out the game tools' Rust version and the gap between local and reviewed offline preparation. Setup and doctor check Rust and Cargo 1.89 or newer. Foundation stays separate. Pocket's target job now checks formatting, lint, unit tests, parity and offline production fixtures. The reviewed snapshot predates these tools. Until it advances, the workflow seeds the target cache using the reviewed Pocket lock and a checksum-pinned foldhash archive before candidate checkout. The workflow change needs owner review before integration. A clean local cache restricted to these versions and checksums passed.

Security review prompted a no-follow open and a regular-file check on the publication lock. Use an output directory you control. Both reviewers cleared the follow-up. Pocket inspection verified 156 publications. The local offline fixture run completed on Apple Silicon with Python 3.13. The Linux container images were unavailable locally.

01:38 UTC. The shared checkout matched the P08 snapshot for every modified path. Applied the reviewed patch without touching the game library. Backed up the installed CLI, verified the signed replacement and repeated the end-to-end test from a new directory with spaces. The test intercepted macOS open to check both ROM paths. After inspection, the load preview matched the production digest. The independent live-screen and Pocket checks exercised the players separately. All 13 developer tests passed, including rejection of Cargo 1.88 and acceptance of 1.89.
