# T01 · Rust boot ROM

## 2026-12-07 · Located the compiler

The goal is to run a small program we write in Rust and observe it executing in an emulator. The current Rust-GB project uses a Rust compiler fork to generate SM83 machine code. Its published LLVM tools can assemble and link for the handheld. The Rust compiler itself needs to be built from source. We are testing that build before committing the runtime to this toolchain. [Upstream toolchain](https://github.com/llvm-z80/rust-z80/tree/09f85704203cf15f2cd1da7f033a2ce1eb540d0d)

## 2026-12-07 · Calibrated the boot test

The headless emulator now sends two different bytes to a running cartridge and checks the replies. A C control built with the verified GBDK signaled ready on frame 67 and answered both challenges on macOS and Linux. A deliberately wrong implementation failed on its first reply. These results validate the test harness. The Rust compiler is building from its pinned sources on Apple Silicon.

The Cloud job launcher rejected the default environment listed by the desktop app, so there is no Cloud execution result yet.

## 2026-12-07 · Booted the Rust cartridge

The pinned compiler built in 10 minutes and 2 seconds on Apple Silicon. Two clean builds produced identical 32 KiB cartridges. The Rust entry signaled ready on frame 67 and answered both challenges correctly in headless macOS and Linux emulators. The upstream Rust-only sprite example also built twice with identical output. The upstream template that links precompiled GBDK objects failed at link time.

Desktop now lists the RGB Cloud environment as ready. The CLI rejected its name and identifiers, so the Cloud build remains pending. Local Linux emulator execution used the Mac-built cartridge. [Build evidence](feasibility.json) · [Reproduction](BUILD.md)

## 2026-12-08 UTC · Replayed the committed local result

A clean clone of `76d8015` reproduced the cartridge and detected both a damaged title and the wrong answer from a deliberately changed Rust build. QA and security review led to those controls and to checks for the compiler, linker, packager and emulator used for the test. The Linux emulator replay also passed. The Cloud build remains open. R01 can use the verified C reference while T02 waits. Token usage for these runs is unavailable. [Measurements](feasibility.json)

## 2026-12-08 UTC · Rechecked RGB Cloud availability

Desktop returned `status: ready` and `runnable: false` for the saved RGB configuration on `main`. The environment is visible, but the launcher has not started a job. The reason is unavailable. [Recorded response fields](feasibility.json)
