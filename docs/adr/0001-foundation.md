# Foundation contracts for the Chromatic pilot

Accepted for the F01 task branch. The observable reference is the C runtime identified by [the lock manifest](../../reference/lock.json). Fetch its source and the selected GBDK package into a disposable directory. Verify their SHA-256 digests before extraction. Keep the upstream build independent of Cargo. A digest change requires a reviewed lock update, even when the release name stays the same.

## Workspace ownership

| Path | Owns | Depends on |
|---|---|---|
| `crates/rgb-vm` | Fixed-capacity context, decode and execution on host or SM83. No allocator. | Core Rust and the portable HAL interface as needed |
| `crates/rgb-hal` (H01) | Interfaces for banked reads, input, frame boundaries and hardware writes | Core Rust |
| `crates/rgb-host` (V01/H01) | Fake HAL, deterministic input and trace capture | VM and HAL |
| `crates/rgb-target` (T01/V02) | Boot, interrupts, memory map, bank switching and the target HAL | VM and HAL |
| `reference/`, `tools/` | Reference identities and host-only build and comparison tools | Independent upstream C build |
| `compatibility/` (R01/R02) | Versioned fixtures, inventory, normalized observations and platform-specific results | Pinned sources and their evidence |

F01 creates the first Cargo member so the host can check the workspace without a target compiler. Add the other members with their first implementations. Target test builds must expose a stable completion or failure result to the harness. T01 chooses the reporting mechanism after demonstrating target compilation.

## Source facts shared by the implementations

The following source links use GBVM commit `bd6f41cc5e05cbe6601dcc7f8e2db89bed527fe3`. Its core files listed here are covered by the upstream MIT notice. [Notice](../../LICENSES/GBVM-MIT.txt)

- Identify an instruction by its byte opcode and a program location by its ROM bank and 16-bit address. The assembly macros encode ordinary 16-bit immediate arguments high byte first. Embedded tables can use a different layout. R02 must check each macro against the dispatch table and handler. [VM_PUSH_CONST and .CASE](https://github.com/chrismaltby/gbvm/blob/bd6f41cc5e05cbe6601dcc7f8e2db89bed527fe3/include/vm.i#L60-L128) · [VM_STEP](https://github.com/chrismaltby/gbvm/blob/bd6f41cc5e05cbe6601dcc7f8e2db89bed527fe3/src/core/vm.c#L548-L625)
- Preserve 16-bit word values and each instruction's signed operand interpretation. Upstream reserves 768 shared words and 64 stack words for each of 16 contexts. Negative variable indices address words relative to the context stack pointer. Report stack positions as offsets in words. Characterize overflow, division edge cases and out-of-range accesses against the C target before treating them as portable semantics. [VM_REF_TO_PTR and SCRIPT_CTX](https://github.com/chrismaltby/gbvm/blob/bd6f41cc5e05cbe6601dcc7f8e2db89bed527fe3/include/vm.h#L45-L82) · [vm_rpn](https://github.com/chrismaltby/gbvm/blob/bd6f41cc5e05cbe6601dcc7f8e2db89bed527fe3/src/core/vm.c#L254-L375)
- A scheduler pass and a video frame are distinct events. The scheduler can return busy repeatedly. The ordinary done/idle path samples input, advances game state and waits for VBlank. R01 must capture exceptions, waits and context switches explicitly. Derive scheduling order from the executing loop, including its counter decrement. [script_runner_update](https://github.com/chrismaltby/gbvm/blob/bd6f41cc5e05cbe6601dcc7f8e2db89bed527fe3/src/core/vm.c#L754-L805) · [process_VM](https://github.com/chrismaltby/gbvm/blob/bd6f41cc5e05cbe6601dcc7f8e2db89bed527fe3/src/core/core.c#L61-L110)

## Comparisons and gates

R01 owns the versioned trace format. Both adapters must accept the same bytecode, initial memory, RNG state and input samples indexed by logical frame. At instruction boundaries compare context ID, bank and PC, stack offset and words, variable writes, scheduler state and ordered hardware events. Compare frame output at an agreed VBlank boundary. Express memory locations in target units. Use separately built noninstrumented ROMs for timing.

Branches run the host workspace check and C reference build on a hosted Linux runner. A successful build establishes that the reference links. R01 supplies behavioral evidence and T01 supplies Rust ROM evidence. The runtime verdict requires a later observed Chromatic demo. Unattended device testing has its own verdict.

Use the Linux x64 build for the shared C reference. Every replay and benchmark must identify the host package and ROM digest. The two platform packages produced different ROM digests from the same GBVM source during F01. [Build evidence](../journal/F01/foundation.json)
