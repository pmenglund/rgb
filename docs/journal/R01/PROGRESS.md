# R01 · A reference for VM behavior

## 2026-12-08 UTC · Started the C reference trace

We can now build the exact C runtime shipped with GB Studio. This step runs a small, original script through that runtime and records what it does at each instruction. Acceptance requires a repeatable trace and a deliberately changed script that the comparison detects. R01 depends on F01. The Linux reference ROM and the local emulator are available while the T01 Cloud build is pending.

## 2026-12-08 UTC · Observed the interpreter execute two scripts

The upstream example printed a success marker without running the VM. We kept its runtime and supplied a small test entry that actually invokes the interpreter. The Linux and Mac builds now show the same stack value, global write, wait and stop. A second script observes two input samples and raises a reset exception. [Trace contract](../../../reference/oracle/README.md)
