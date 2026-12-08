# V02 · Run the Rust interpreter inside a cartridge

T02 exercised hardware registers directly. V02 will run the same game bytecode through the pinned C interpreter and the Rust interpreter on emulated SM83 CPUs. The first comparison covers the stack, variable writes, input across a wait, stopping and raising an exception. This is a test of the running cartridge with fixed memory. [Implementation plan](plan.md)

## Local cartridge result

Both fixtures ran from linked ROM, using the same fixed-memory Rust VM already tested on the host. The emulator read the VM’s committed stack and all 768 globals at each boundary. The resulting 13 events matched the pinned C traces. Pressing A, then Right across a wait produced the expected values 16 and 1. Both cases also wrote two bytes to the background map during VBlank.

Two clean builds matched byte for byte. A cartridge compiled with its global store removed still reported the intended write, but the next memory snapshot exposed the missing value. The same ROM replayed in offline Linux. These traces describe two instrumented test scripts. The playable demo and performance measurements have separate pilot steps.

Run `cargo xtask verify-target-vm` with the [T01 compiler and emulator](../T01/BUILD.md). Set `RGB_LLVM_BIN` if the LLVM tools are outside the compiler build tree. Local artifacts go to `target/v02/` or `RGB_EVIDENCE_DIR`. To repeat the [offline Linux replay](../T02/PROGRESS.md#linux-emulator-replay), mount that artifact directory read-only at `/artifacts` and use `tools/test-target-vm.py /artifacts/rgb-vm-rom.gb /artifacts/layout.json /tmp/replay.json` with the pinned Python. Compare the output with `docs/journal/V02/target-traces.json`.

[Target traces](target-traces.json) · [Memory layout](target-layout.json) · [Run record](target-run.json)

The review added direct checks on both CPU byte stores for each script word. This catches a missing write even when the value in RAM would stay the same. The target adapter also sampled each of the eight buttons and an A+Right chord. It applied a 32-write video batch over seven VBlanks in order and distinguished addresses unavailable on monochrome hardware from writes that can be retried next frame.

A clean checkout exposed two byte layouts for the same code. Cargo included absolute paths when identifying the three local crates outside the example’s workspace, which changed the order of linked functions. The verifier now builds the cartridge and its path dependencies as members of a single temporary workspace. Four independent checkout paths produced the same crate identities and ROM digest. Both versions of the deliberate fault still have to fail.

A fresh clone of `524de8a` reproduced the ROM, both C fixture traces, all port checks and both deliberate failures. The local V02 tests passed. Cloud, hosted CI and the Chromatic remain pending. [Per-step token usage](token-usage.json)
