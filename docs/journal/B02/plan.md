# B02 · Measure the Rust game

Started 2026-12-08 04:36:43 UTC from `72af953`. B01 established the [approved limits](../B01/PROGRESS.md). P01 supplies a playable production cartridge and a matched 66-frame controller replay. The hypothesis is that the Rust game retains sufficient time and memory for more content.

1. Compile the four B01 workloads for the actual SM83 Rust VM. Verify the linked bytes, real controller input, scheduler outcomes and global 7. Mask interrupts during intrinsic calls, calibrate the clock with eight NOPs and sum calls within each logical frame.
2. Run both P01 production cartridges with interrupts enabled. Verify the published hashes, maps, pixels and IRQ cadence. Measure full physical frames, excluding only validated LCD polling instructions. Account conservatively for instruction timing at frame boundaries.
3. Measure the 128 KiB cartridge layout, unused banks, fixed-bank space, static data and replay stack use. Repeat stack observations with complementary markers. Compare the Rust measurements with C.
4. Record each gate and the result. A missed budget fails the pilot. Missing evidence leaves the associated verdict pending. Run fault controls, repeat from a clean location and recheck the cartridge in offline Linux. Obtain QA and architecture reviews before committing. Add token usage before the next step.

The CPU limit is 56,179 T-cycles per frame. The game must match the reference pace and leave at least two whole banks, 512 fixed-ROM bytes, a 512-byte initial stack gap and 256 bytes at deepest observed gameplay stack use. Toolchain and emulator pins are in `reference/rust-target.json` and `reference/lock.json`. Cloud, hosted CI and physical Chromatic verification remain pending.
