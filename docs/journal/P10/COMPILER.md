# SM83 compiler distribution

The [target lock](../../../reference/rust-target.json) fixes the Rust, LLVM and Rust-GB revisions. The [download pins](../../../reference/prebuilt.json) fix each compressed archive. Setup authenticates the whole file before unpacking, checks the embedded revision and tool checksums, runs the compiler in staging and publishes the directory only after it passes. The cache lives in `~/.local/share/rgb/sm83/downloads/`. A bad cached file stops setup. Inspect the reported file and move it aside before downloading a replacement.

## Build a Mac release candidate

Use a clean Apple Silicon workspace with a neutral absolute path. Put HOME, CARGO_HOME and TMPDIR under that directory before checking out sources. Use Python 3.13, CMake, Ninja, Xcode command-line tools, jq and a host Rust compiler. Follow the [T01 source checkout](../T01/BUILD.md#build-the-existing-compiler) and run these commands from RGB, with `BUILD` pointing to the directory containing `rust-z80`.

```sh
RGB_BUILD_JOBS=8 sh tools/build-sm83-toolchain.sh "$BUILD/rust-z80"
python3 -B tools/pocket/pack-compiler.py --macos "$BUILD/rust-z80" "$BUILD/sm83-macos-arm64.tar.gz"
```

The packer includes the stage-1 sysroot and the LLVM utilities used for ROM tooling. It omits the bootstrap compiler’s optional host sanitizer libraries, skips both Rust source links, rejects other symlinks and checks Mach-O signatures. Rust and LLVM notices come directly from their pinned Git objects. No uploader runs in the packer. Inspect the paths and notices, record the archive size and SHA-256, and use a separate home directory to test the archive through setup. Keep the pinned packager, PyBoy installation and Cargo inputs available when testing offline. Require `cargo xtask verify-target`, a standalone build and a load preview before publication. Verify the public download independently after release.

## Linux

The Linux package is the existing x86-64 export from two matching cold builds. Its archive hash must also match [the reviewed Pocket pin](../../../reference/pocket-compiler.json). The original two-export packaging command and the PR restore checks still apply.

## Reference behavior

For cartridge names and color flags, the implementation follows the file naming and header format used by [Rust-GB cargo-gb](https://github.com/zlfn/rust-gb/blob/1f4c0856e13ec4d71f801899e0c64f78cd94e924/tools/cargo-gb/src/main.rs#L187-L216) and [gb-header-fix](https://github.com/zlfn/rust-gb/blob/1f4c0856e13ec4d71f801899e0c64f78cd94e924/tools/gb-header-fix/src/lib.rs#L374-L379), also lines 486–502. Revision `1f4c0856e13ec4d71f801899e0c64f78cd94e924` is MIT. The [notice](../../../LICENSES/Rust-GB-MIT.txt) travels with the game. RGB validates the resulting bytes independently.
