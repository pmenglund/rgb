# Why lighting the lantern costs more in Rust

**Clearing the VM dominates the activation spike. Fetching bytecode explains much of the remaining interpreter cost.** The measurements below count emulated SM83 T-cycles in the two unmodified production cartridges. All 66 frames reproduced the original timings, pixels, map and IRQ cadence with the probes enabled.

## The first lantern update

| Work inside physical frame 38 | Rust T-cycles |
|---|---:|
| Clear VM storage | 37,416 |
| Run the script scheduler and interpreter | 17,588 |
| Frame I/O, including controller sampling | 1,500 |
| Remaining game logic and other active work | 3,008 |
| **Total active** | **59,512** |

The Rust game calls `Vm::reset` when A starts the script. The generated SM83 code clears 1,665 consecutive bytes, including 768 global words and 64 stack words. The single call began in frame 37, used 2,720 cycles there and another 37,416 in frame 38, for **40,136 cycles** including CALL and return. The C game clears its shared storage at initialization. Starting the lantern reuses a context and sets its program counter, bank, stack pointer and flags. That banked launch call took **1,296 cycles**, all in frame 37.

The C game spent 4,560 of its 6,880 active cycles in the scheduler on frame 38. Over frames 37–39, covering the entire lantern script, the two scheduler calls together cost **30,904 cycles in Rust and 6,000 in C**. The phases cross physical frame boundaries. The first visible lighting change arrives on the same scanout in both builds. [Per-frame and per-function measurements](profile.json)

In a disposable Rust build, the only source change removed the two array clears from reset. This is valid for this one-shot experiment because startup already zeroed the arrays and the game can light the lantern only once. That cartridge matched the C game and all 66 expected frames. Frame 38 dropped from **59,512 to 19,356 active cycles**. The worst conservative upper bound was 19,420, below the approved 56,179. This experiment leaves the recorded production verdict in place. A reusable implementation needs distinct operations for starting a script and resetting the whole VM, with tests for persistent globals and repeated launches.

## The cost paid by each instruction

| Intrinsic workload | C total | Rust total | Rust fetching bytecode, including its nested cartridge reader |
|---|---:|---:|---:|
| Copy eight words | 39,568 | 215,368 | 114,048 across 81 bytes (53%) |
| Push and pop 32 words | 48,020 | 262,692 | 139,392 across 99 bytes (53%) |

Each successful call to `Stream::byte` took **1,408 cycles**, including 628 in `FixedScript::read_rom`. The source constructs and validates a ROM address, checks the bank and slice range, loads the byte and advances the cursor. The compiled path allocates stack space, moves values between registers and stack slots, and calls the cartridge reader for each byte. Reading a 16-bit operand calls this byte path twice. The comparison establishes the cost of the whole path; it does not isolate the cost of an individual bounds check.

C's pinned `VM_STEP` dispatcher is hand-written SM83 assembly. It loads the script pointer into HL, reads the opcode with `ld a,(hl+)`, then copies the operand bytes from that advancing pointer before calling the handler. Both versions still pay for dispatch and executing the instruction. For scale, Rust's actual word-store helper used only 1,216 cycles across all 16 writes in the copy benchmark.

A second disposable build added `#[inline(always)]` to the byte and cartridge readers. All four intrinsic timings stayed identical. A checked decoder that validates a contiguous operand range once is a better next experiment than changing inline hints alone. Preserve truncation errors, bank boundaries and PC semantics when comparing such a candidate. [Disposable build measurements](profile-controls.json)

## Reproduce the production measurements

Run `cargo xtask verify-profile` with the same [pinned target compiler and emulator](../T01/BUILD.md) as B02. `RGB_GAME_C_DIR` can point to a verified production C build. The verifier rebuilds Rust, checks the ROM identities, measures each call family in a separate replay, compares every frame or scheduler pass with B02, then repeats the profile and rebuilds both diagnostic controls in scratch directories. The phase counters include the CALL and return and subtract the same LCD polling cycles as B02. A nested function's cycles are already in its parent. The JSON call counts indicate starts in that frame, including calls that finish in a later frame.

In the Mac production ELF the reset call is at 0x0f88, after loading length 0x0681 and destination 0xc00a. At the source level, compare [Rust script activation](../../../examples/demo-rom/src/lib.rs), [Rust reset and decoder](../../../crates/rgb-vm/src/lib.rs), [fixed-ROM reads](../../../crates/rgb-target/src/lib.rs) and [the C game](../../../reference/demo/test.c). The pinned MIT GBVM reference defines initialization at line 658, script launch at line 682 and the dispatcher at line 548. [Upstream VM](https://github.com/chrismaltby/gbvm/blob/bd6f41cc5e05cbe6601dcc7f8e2db89bed527fe3/src/core/vm.c#L548)
