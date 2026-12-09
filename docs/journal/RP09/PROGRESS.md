# RP09 · Game Boy Color compatibility

Started 2026-12-09 06:00:42 UTC at
`d29d82a7182a0e808fdd7eaa6e10f76613205866` on
`task/RP09-cgb-compatibility`. RP08 supplied a working DMG oracle.
Test whether a separate color startup, banking, palette, transfer and
speed model can exercise an independent CGB-only game and paired Rust
diagnostics without changing the DMG results. Check cgb-acid2 separately
from clock behavior. Stop a case on uncertain rights or identity. Require
observable color interaction and reviewed signals for both emulators.

**06:11 UTC.** The four CGB and ten DMG cases passed on macOS and
offline Linux with matching files. Two clean builds of all six diagnostic
pairs matched. The four existing DMG pairs kept their original bytes.
The [color game](../../../compatibility/rgb-pocket/cgb-results/gbc-conway.json)
uses double speed and matched the independent simulation at all nine
checkpoints. Three earlier samples differ. The [static image test](../../../compatibility/rgb-pocket/cgb-results/cgb-acid2.json)
matched after RGB555 expansion. Separate clock tests cover a speed
round trip that leaves the next normal cycle two dots out of phase.

**06:16 UTC.** The native Mac check verified all 14 color frames after
waiting for the asynchronous display update. The CPU check passed 498,000
vectors. QA added a reason to reject new differences outside the selected
Life checkpoints. A changed second picture now fails. Architecture review
identified video memory wrapping at 0x9fff. Transfers now stop there.
The status after overflow is a deterministic assumption pending hardware.
New tests cover successive HBlanks, cancellation, HALT, independent OAM
buses and both speeds. Repeated the aggregate, private synthetic checks
and Linux comparison. The [run record](20261209T060042Z.json) includes
the evidence hashes and the remaining timing limits.

**06:19 UTC.** HBlank DMA can now suspend an instruction before its
write reaches the bus. Tests verify that the transfer sees the original
byte at both CPU speeds. Architecture review confirmed both fixes.
The aggregate, synthetic private cases, public comparisons and 498,000
CPU vectors passed again. A future change can move speed, WRAM and DMA
register ownership from the LCD to the bus. That refactor spans both
clock domains and is separate from the observed transfer errors.
Simultaneous speed changes and HBlank DMA remain unverified.

**06:22 UTC.** Pinned the reviewed CI checkout to
`0af998d4f8b98f1b6ee9590081b61131c035da50`. Actionlint passed.
Ran `sh tools/pocket/ci.sh` with `compatibility`, `verify` and
`evidence` in separate offline containers using the pinned tree and
Mac-built cartridges. All dashboard files matched the Mac results.
Linux verified 519 calls across 14 tools and 86 selected files in a
93-second scripted run. Its manifest SHA-256 was
`0e73c36969df4754e5c883d850be40252ef0049fa2fdd0b5daa2d70359dfdaca`.
Both `sh tools/pocket/replay.sh` modes on Mac verified the named and
faulty recordings through frame 20. The local ARM Docker VM reports
2,066,329,600 bytes of memory. A cold native Linux compiler build and
hosted PR remain pending. No upload.
