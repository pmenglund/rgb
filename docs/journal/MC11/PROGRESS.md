# MC11 · Return from a running game

Shared implementation window from 2026-12-23T20:44:11Z to 2026-12-23T21:34:38Z on the isolated integration branch at baseline `f509193`. The [phase plan](../../initiatives/multicart/phase-2.md) records dependencies and acceptance criteria.

Each game unwinds to the launcher. The exact hold threshold is 30 input samples. Releasing the two buttons in successive samples is safe. In each of the plain and inspected profiles, the same Pocket machine returned 100 times with a stable stack. PyBoy covered the six directed changes and same-game restarts. Native key events opened Raven and released Space and Return separately. The menu after return and reopen matched its original pixels.

The wave register reads 0x7F while silent. The audio check now verifies its actual disabled value and zero sample peak. Title comparisons synchronize to the animation counter.

[Reproduction commands and measurements](2026-12-23-local.json). Full artifacts stay private under `target`.
