# R01 · A reference for VM behavior

## 2026-12-08 UTC · Started the C reference trace

We can now build the exact C runtime shipped with GB Studio. This step runs a small, original script through that runtime and records what it does at each instruction. Acceptance requires a repeatable trace and a deliberately changed script that the comparison detects. R01 depends on F01. The Linux reference ROM and the local emulator are available while the T01 Cloud build is pending.

## 2026-12-08 UTC · Observed the interpreter execute two scripts

The upstream example printed a success marker without running the VM. We kept its runtime and supplied a small test entry that actually invokes the interpreter. The Linux and Mac builds now show the same stack value, global write, wait and stop. A second script observes two input samples and raises a reset exception. [Trace contract](../../../reference/oracle/README.md)

## 2026-12-08 UTC · Verified the committed C reference

QA caught a bank number that did not match the fixture’s fixed ROM location. Both builds now report bank zero. The trace records the two CPU stores used to write each test word, even if its value stays the same. The verifier checks every semantic field.

Fresh builds of `1e62fb9` passed on Apple Silicon and in offline Linux x64 containers. Both reproduced the trace and caught the deliberate fault at the first stack byte. Hosted CI remains pending on the local branch. [Run record](reference-run.json) · [Token usage](token-usage.json)
