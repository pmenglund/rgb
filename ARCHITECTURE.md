# Architecture proposal

One repository, one Cargo workspace for Rust crates, a separately pinned upstream reference (submodule or locked fetch, choose in foundation task), Go host tooling when justified. Proposed paths are contracts to refine in the foundation task, not existing code.

| Area | Responsibility |
|---|---|
| crates/rgb-vm | Portable no_std bytecode decoding, stack, arithmetic, variables, control flow, scheduler and VM context; fixed memory; explicit integer semantics |
| crates/rgb-hal | Hardware interface: frame/VBlank, input, graphics, banking, timers, save and audio boundaries |
| crates/rgb-target | SM83 boot/linker/ROM integration, interrupts, target HAL, narrowly scoped unsafe/assembly |
| crates/rgb-host | Host execution and fake HAL, traces, deterministic replay |
| tools/ | Go orchestration, emulator adapters, build/benchmark tooling, HIL runner |
| reference/ | Pinned upstream source/build adapter; never silently change oracle |
| compatibility/ | Generated inventory, fixtures, minimized failures and validation manifests |
| docs/ | ADRs, task journals, publication and workstreams |

Define bytecode encoding and operand endianness, memory layouts and bounds, banked addresses, context/stack model, arithmetic overflow and signedness, scheduler semantics, frame/tick boundary, deterministic clock/RNG and trace schema before broad implementation. Extract from the exact upstream revision, not guesses. VM and host harness progress even if target compilation blocks. Avoid overabstracting hot paths; measure generated SM83 code and inspect assembly. Keep target panic/recovery policy explicit; target test ROMs must terminate/report deterministically.

## Execution environments
Codex Cloud Linux: isolated parallel tasks, reproducible compiler/GBDK/emulator setup; verify setup caching, build limits, network availability and actual toolchain feasibility. GitHub Actions: independent clean builds, lint/tests, differential/fuzz/performance checks, merge/release gates. Mac: trusted dedicated HIL runner, exclusive device access, queued jobs, no secrets exposed to untrusted code. Offline Mac should leave hardware jobs pending/deferred rather than imply a pass; define branch vs release gate policy. Do not assume direct cloud access to USB.

## Test contract
Compile the C oracle and Rust target from pinned inputs; run equivalent bytecode and initial conditions. Capture normalized PC, stack, variables, context state, memory writes, bank state and hardware events at agreed boundaries. Test opcodes, edge cases, valid generated programs, deterministic input replays, visual frames and timing; separately characterize malformed input and undefined behavior. On divergence store seed, ROM hashes, first mismatch and minimized repro. Hardware trace instrumentation may perturb timing; use separate noninstrumented timing runs. Compare logical frame indices, not host webcam timestamps. Keep C oracle independent of Rust implementation; validate harness with deliberately injected faults.
