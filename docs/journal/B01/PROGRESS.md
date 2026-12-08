# B01 · Set performance limits from the C reference

## 2026-12-08 UTC · Started the baseline

The performance decision is how much headroom a Rust game must retain while preserving the pace of the C version. We will measure repeatable scheduler workloads on a separate C cartridge, record linked ROM and RAM usage, and distinguish CPU stack use from the VM’s script stack. The owner will decide the material thresholds after seeing the measured margins.

## What the C cartridge measured

On both builds the heaviest script pushed 32 words and completed in two scheduler calls in the same logical frame. With interrupts masked, those calls used 48,020 of the frame’s 70,224 T-cycles (68.4%). Copying eight words used 39,568 cycles. Reading input across a wait took 3,144 cycles on the first logical frame and 2,840 on the next. The test observed the two expected input values, 16 and 1. A script containing only STOP cost 1,416 cycles.

The reference fits in a 128 KiB cartridge. The Linux build occupies 77,181 linked ROM bytes and the Mac build 77,238. Both leave 1,061 bytes in the fixed bank. Both link 7,064 bytes of relocatable WRAM. The initial gap between static data and the machine stack is 712 bytes. The deepest observed write during these calls left 683 bytes between static data and that write. These measurements cover the four scripts, including their driver and linked game assets.

## Approved Rust pilot budgets

On December 7, 2026 (Pacific time), the owner approved these limits. Rust may use more resources than C while meeting every target below. B02 will use these limits to evaluate the Rust demo.

- **Pace and input.** Match the C demo on every logical frame where input, visible output or game state changes. Compare the same bytecode, samples, assets and game settings.
- **Room per frame.** Allow at most 56,179 active T-cycles per logical frame (80% of a DMG frame). Sum scheduler calls sharing a frame in the four benchmarks. In the demo, leave interrupts enabled, measure each physical display frame, and count game logic, rendering, audio and interrupt work, excluding idle waits and avoiding double counting. A demo result must measure the full active frame.
- **Room for content.** Use the same 128 KiB cartridge with at least two full 16 KiB ROM banks available for more content and at least 512 bytes available in the fixed bank. Require at least 512 bytes between static data and the initial CPU stack, and at least 256 bytes above static data at the deepest observed stack use during demo replay. Account for absolute allocations and heap use before reporting free memory.
- **Verdict.** Report a missed limit as a pilot failure. A missing measurement leaves that verdict pending. B02 needs a running Rust target and P01 supplies the demo replay. These C numbers alone establish no Rust performance result.

[Linux report](linux.json) · [Mac report](macos.json) · [Build and measurement method](../../../reference/benchmark/README.md)

Independent QA found an interrupt inside an early benchmark run. Masking interrupts for the microbenchmarks removed 1,112 cycles from the heaviest workload. The reports now include the stack addresses and usage-file digest behind the memory measurements. Hosted CI remains pending under the local-branch decision.

A clean clone of `4a3988d` reproduced the Mac build and the Linux emulator replay. Removing the interrupt mask from the cartridge triggered a verifier failure. QA rechecked the call sequence, reports, and stack calculations. [Run record](baseline-run.json) · [Token usage](token-usage.json)
