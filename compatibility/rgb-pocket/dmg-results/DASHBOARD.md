# DMG compatibility

[Hardware checks](../HARDWARE.md) await direct device observations.

| Case | Behavior | Pocket | PyBoy | Comparison | Chromatic | Nintendo DMG |
| --- | --- | --- | --- | --- | --- | --- |
| [mooneye-ei_sequence](mooneye-ei_sequence.json) | Delayed EI and interrupt sequence | pass | pass | pass | pending | pending |
| [mooneye-if_ie_registers](mooneye-if_ie_registers.json) | Forced IF interrupt with IE enabled | pass | pass | pass | pending | pending |
| [mooneye-daa](mooneye-daa.json) | Decimal adjust accumulator and flags | pass | pass | pass | pending | pending |
| [mooneye-tim00](mooneye-tim00.json) | TIMA every 1024 clocks at 4096 Hz | pass | pass | pass | pending | pending |
| [dmg-acid2](dmg-acid2.json) | DMG pixels against the published image | pass | pass | pass | pending | pending |
| [gb-pong](gb-pong.json) | Paddle motion, pause, resume and ball position | pass | pass | pass | pending | pending |
| [sprites](sprites.json) | Object priority at unequal and equal X | pass | pass | pass | pending | pending |
| [window](window.json) | Background scroll and moving window edge | pass | pass | pass | pending | pending |
| [interrupts](interrupts.json) | One VBlank interrupt per alternating tile | pass | pass | pass | pending | pending |
| [banks](banks.json) | Switchable MBC5 bank markers | pass | pass | pass | pending | pending |
