# H01 interface contract

The portable VM reads script bytes through `rgb_hal::Cartridge` and accesses game-frame I/O through `rgb_hal::FrameIo`. Both traits work without an allocator. `rgb_host::Host` implements them for testing with a borrowed ROM image and input replay.

| Operation | Observable behavior |
|---|---|
| ROM read | CPU addresses 0x0000–0x3FFF use the fixed bank. The 0x4000–0x7FFF window uses the requested eight-bit GBVM bank. The host records each read with its requested bank, mapped address and result. Reads past the supplied image return `None`. |
| Sample input | Logical frame zero uses the first decoded input byte. Reading repeatedly returns the same sample within a frame. A replay with no entries yields zero. The final sample persists. |
| End a frame | Wait for VBlank, apply the submitted writes in order while access is legal, then sample input for the next logical frame. A frame-start event carries its index and input. Callers choose when to advance. A busy scheduler pass can run again with the same input. |
| Video write | Video RAM, OAM and the selected display registers have checked addresses. The adapter returns the number of writes applied. The caller keeps any remaining suffix. The fake can limit writes per VBlank, and preserves repeated equal values. Frame events identify which side of the boundary a write occurred on. |

The host event log exposes requested hardware operations. LCD timing, VRAM access restrictions and rendered pixels require target integration and emulator evidence. V02 owns the cartridge adapter. The hardware register addresses and decoded input bits are interface facts. The implementation is original Rust. The pinned upstream runtime keeps samples in `input_update` and advances game state in `process_VM`. [GBVM input.c](https://github.com/chrismaltby/gbvm/blob/bd6f41cc5e05cbe6601dcc7f8e2db89bed527fe3/src/core/input.c#L24) · [GBVM core.c](https://github.com/chrismaltby/gbvm/blob/bd6f41cc5e05cbe6601dcc7f8e2db89bed527fe3/src/core/core.c#L61) · [Retained MIT notice](../../../LICENSES/GBVM-MIT.txt)
