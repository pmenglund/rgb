# MC05 · Run the multicart command from a host shell

2026-12-14 00:56:03 UTC · Starting at 12596e9, reproduce the compiler selection failure and verify the same three-game command with the default Homebrew Rust on PATH. Expect the temporary build shell to be the missing dependency. Check the original ROM digest, explicit toolchain precedence and failure on missing or invalid pins. Keep the host compiler unchanged.

2026-12-14T01:03:41Z · Finished local verification and review after 458 seconds. The original command ran from a clean host shell after installing the verified T01 tools and the pinned Python environment in the documented per-user directory. The initial attempt using macOS Python 3.9 failed on artwork generation. The multicart build now selects the installed Python 3.13 along with the target tools. Host Rust remains unchanged.

Both the Mac build and the offline Linux CI reproduction produced the original 512 KiB ROM. All three games passed the PyBoy and Pocket smoke checks. The regression test covers PATH precedence, a missing local installation, and rejection of an incorrect compiler revision. The security reviewer flagged the new shell helper for explicit inclusion in the commit. See [run.json](run.json) for commands, digests and remaining validation limits.
