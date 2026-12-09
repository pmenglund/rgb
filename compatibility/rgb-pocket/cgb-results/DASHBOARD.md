# CGB compatibility

[Hardware checks](../HARDWARE.md) await direct device observations.

| Case | Behavior | Pocket | PyBoy | Comparison | Chromatic | Nintendo CGB |
| --- | --- | --- | --- | --- | --- | --- |
| [cgb-acid2](cgb-acid2.json) | Color, tile banks, flips and object priority against the published image | pass | pass | pass | pending | pending |
| [gbc-conway](gbc-conway.json) | Launch Gosper, pause, step twice through age colors and clear | pass | pass | pass | pending | pending |
| [palette](palette.json) | Palette data changes the red square to blue | pass | pass | pass | pending | pending |
| [graphics](graphics.json) | General DMA from WRAM 3 to VRAM 1, then horizontal tile flip | pass | pass | pass | pending | pending |
