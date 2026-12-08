# V02 · Run the portable VM on SM83

Started 2026-12-08 03:51:34 UTC from `b96f99c`. V01 supplied the interpreter, H01 the hardware interfaces, Q01 the independent comparison, and T02 the verified local cartridge build. The owner approved the local path. T01 Cloud and physical Chromatic execution remain pending.

## Outcome and work

1. Add a fixed-ROM reader and physical joypad/VBlank implementation in `crates/rgb-target`. The pilot uses a flat cartridge. Bound script reads to linked ROM and preserve ordered partial video writes.
2. Link `rgb-vm` into a test cartridge with static work RAM. Execute the exact two R01 fixture programs. Trace instructions, scheduler results and committed memory. Use real emulator buttons for input.
3. Compare every semantic field with both pinned C traces. Verify the VBlank transaction, reproducible ROM and a compiled fault which drops a global write. Replay the Mac-built ROM on offline Linux. Run workspace and target checks.
4. Obtain QA and architecture reviews, then commit. Replay the committed implementation from a clean checkout before closing the journal.

## Decisions and evidence

The trace cartridge is for semantics. B02 needs a separate uninstrumented timing build. A target link failure needs a minimal reproducer before considering compiler changes. The pilot uses a 32 KiB ROM and 8 KiB WRAM. Check the linked memory regions and keep fixture and trace limits explicit. Save commands, pins, ROM and trace digests, memory measurements, failures and token usage alongside [the progress log](PROGRESS.md). The result must distinguish local target emulation, Cloud and hardware.

## Progress

The adapter, cartridge and independent C comparison have passed locally. The tests cover both physical byte stores for each script write, including a write of the same value. A separate cartridge case covers nine button samples and a 32-write batch that spans seven VBlanks. QA and architecture feedback led to static VM initialization, explicit unsupported-address reporting and additional physical-store checks. A fresh independent checkout reproduced the reviewed artifacts at 524de8a after fixing path-dependent crate identities. Local V02 is complete. The [run record](target-run.json) contains the retained build, test and review evidence.
