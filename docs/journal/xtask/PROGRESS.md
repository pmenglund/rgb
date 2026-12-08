# Running RGB tasks through Cargo

On 2026-12-08, the project moved its 13 Make targets to `cargo xtask`. Developers can build Lantern Room with `cargo xtask demo` and list every task with `cargo xtask --help`. The upstream GBVM test cartridge still builds with its own Makefile.

Local verification on Apple Silicon used the pinned compiler, emulator and C reference archives. The host checks passed, the boot cartridge answered the emulator challenges, and the playable Rust ROM matched the recorded P01 SHA-256. The full pilot replay matched all 66 frames and rebuilt the evidence ZIP with the Cargo runner sources. The profile check reproduced the timing measurements twice, including the existing lantern CPU budget miss.
