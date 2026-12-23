# MC07 · Match the cartridge to the completed picture

Shared implementation window from 2026-12-23T20:44:11Z to 2026-12-23T21:19:25Z on the isolated integration branch at baseline `f509193`. The [phase plan](../../initiatives/multicart/phase-2.md) records dependencies and acceptance criteria.

The shared V2 writer fits before sprite memory. The menu, game and save prompt publish via the same selector. A tap on Plate is visible with the correct coordinates and latch in both headless and attached sessions. In the combined timing probe, the tile changed at cycle 4,308,328 and the selector at 4,309,072 on line 148. The shortest observed time left in VBlank was 2,680 cycles. Static allocation leaves 304 bytes before sprite storage.

LY can read zero before VBlank ends. Waiting on STAT fixed a partial update. Scanning both battery slots crossed a display boundary. The menu now finishes the current picture, blanks at the following VBlank and scans with the LCD off.

[Reproduction commands and measurements](2026-12-23-local.json). Full artifacts stay private under `target`.
