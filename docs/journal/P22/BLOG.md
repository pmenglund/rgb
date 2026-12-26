# Shipping the path we test

The Rust command could already build, edit and replay a game. Someone installing the previous source package still got the Python command. The release workflow reproduced the archive perfectly, including that difference.

For P22 we installed from an extracted archive, moved the source away and gave the installed command an empty home and dependency caches. After setup, we switched Cargo and pip to offline operation. Each of the five starters had to produce a cartridge and pass its own tests through the generated launcher.

The most useful test began after those first five successes. We opened Beacon Shift through the same local interface the browser uses, moved the starting position two columns to the right and recorded a walk. The first checkpoint had to report column four. Both checkpoints needed an image, and PyBoy had to agree with the Rust engine on every observed field and pixel. The original production cartridge had to keep its digest through the whole experiment.

[Progress](PROGRESS.md) · [Run record](run.json) · [Clean installation test](../../../.github/scripts/clean_install.py)
