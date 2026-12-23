# MC13 · Restore independent progress

Shared implementation window from 2026-12-23T20:44:11Z to 2026-12-23T21:34:38Z on the isolated integration branch at baseline `f509193`. The [phase plan](../../initiatives/multicart/phase-2.md) records dependencies and acceptance criteria.

Pocket and PyBoy both saved and reopened all three games, canceled and confirmed New Game, and refused to overwrite newer or damaged slots. Six additional cold starts exercised a mid-realm checkpoint, both continue states, returning to the menu directly from Game Over, the exhausted ending and Credits. Both save profiles passed. Pocket exported only committed RAM, requiring a new generation, disabled RAM and a match with physical bytes. The interrupted-write control kept the previous generation. The record test interrupts a replacement at every byte boundary. The native exercise covers writer contention, forced close failure, retry and replay from the correct private copy.

A checksum over all 59 bytes took an extra picture at six rune pickups and three checkpoints. The writer now precomputes the contribution of zero padding. The reader independently recomputes the entire CRC. The full route retained all nine observations.

[Reproduction commands and measurements](2026-12-23-local.json). Full artifacts stay private under `target`.
