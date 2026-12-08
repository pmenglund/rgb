# Q01 · Generated C/Rust comparisons

## 2026-12-08 UTC · Started differential testing

R01 can observe the running C interpreter, R02 identifies its bytecodes, and V01 executes nine of them in Rust. This step will generate valid scripts from recorded seeds, give both runtimes the same bytes and inputs, and compare each instruction and scheduler event. It must also catch a deliberately faulty implementation, reduce the failing script, and save a replayable regression.

## 2026-12-08 UTC · Detected and reduced a real execution fault

All 32 generated programs matched both C cartridge builds across 830 executed instructions, including nine opcodes and four scheduler outcomes. Repeating the suite with the same seed range produced byte-identical reports for the Linux-built cartridge. A temporary Rust build that dropped a global store failed on seed zero. The reducer kept the same mismatch and shortened the script from 26 operations to four. [Replay instructions](REPLAY.md) · [Fault evidence](injected-fault.json)

## 2026-12-08 UTC · Validated the saved regression and corpus

QA found that hand-edited regression cases could contain out-of-range variables or a nonterminating final instruction. The harness rejects those inputs before execution. It now checks every seed against the saved result for its ROM and runs the four-instruction regression directly against both the correct and faulty binaries. The original and reduced failures first diverge in committed globals at the POP instruction. [Mac-built ROM results](mac-build-results.json) · [Linux-built ROM results](seeded-results.json)

## 2026-12-08 UTC · Reproduced the committed differential suite

A fresh local checkout of `da604e7` rebuilt both Rust binaries, matched the reviewed seed corpus twice, and reproduced the minimized failure. The final offline Linux CI-equivalent run also passed. Selected JSON reports are saved locally. Hosted CI and artifact retention remain pending. [Results](comparison-run.json) · [Token usage](token-usage.json)
