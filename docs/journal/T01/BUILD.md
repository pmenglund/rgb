# Reproduce the T01 boot test

Run the commands from the RGB repository root with Git, jq, stable Cargo and rustc 1.89 or later, a C/C++ build toolchain, CMake, Ninja and CPython 3.13. Build outside the checkout. For a persistent installation used by target tasks and generated games, replace the `BUILD=$(mktemp -d)` line below with `BUILD="$HOME/.local/share/rgb/sm83"` and run `mkdir -p "$BUILD"`. Use an empty directory for a fresh setup. Use the exports below for custom locations and direct `cargo gb` commands. [Automated setup](../../../README.md#set-up-game-development) handles the default installation. F01's host check remains available through `cargo xtask verify`.

## Build the existing compiler

```sh
BUILD=$(mktemp -d)
git init -q "$BUILD/rust-z80"
git -C "$BUILD/rust-z80" fetch --depth=1 https://github.com/llvm-z80/rust-z80.git "$(jq -r .rust.commit reference/rust-target.json)"
git -C "$BUILD/rust-z80" checkout --detach FETCH_HEAD
git -C "$BUILD/rust-z80" submodule update --init --depth=1 src/llvm-project src/tools/cargo library/backtrace
sh tools/build-sm83-toolchain.sh "$BUILD/rust-z80"
```

The upstream bootstrap verifies its stage-zero compiler downloads and builds its LLVM submodule locally. The script selects the native LLVM backend and SM83, and builds the host libraries required for Rust procedural macros. Set `RGB_BUILD_JOBS` to adjust CPU and memory use.

## Prepare the ROM packager and emulator

```sh
cargo install --locked --root "$BUILD/packager" --git https://github.com/zlfn/rust-gb --rev "$(jq -r .rust_gb.commit reference/rust-target.json)" cargo-gb
cargo fetch --locked --manifest-path examples/boot-rom/Cargo.toml
cargo fetch --locked --manifest-path tools/rom/Cargo.toml
python3.13 -m venv "$BUILD/emulator"
"$BUILD/emulator/bin/python" -m pip install --require-hashes --only-binary=:all: -r tools/emulator-requirements.txt
```

## Build twice and boot

```sh
HOST_TRIPLE=$(rustc -vV | sed -n 's/^host: //p')
export PATH="$BUILD/rust-z80/build/$HOST_TRIPLE/stage1/bin:$BUILD/packager/bin:$PATH"
export RGB_EMULATOR_PYTHON="$BUILD/emulator/bin/python"
cargo xtask verify-target
```

The verifier builds the fixture in two temporary directories with offline Cargo, checks the lockfiles and compares the ROM bytes. It then boots the result and challenges the running code through work RAM. It prints the ROM digest, the frame at which the fixture signaled ready and the two replies. The emulator uses its own replacement boot ROM.

The verifier checks the locally built compiler and linker against the bootstrap manifest, Cargo’s installation record for the packager, and the PyBoy distribution. Apple Silicon has a reviewed cartridge digest. On a new build host, run `cargo gb build` inside `examples/boot-rom`, then run the root’s `tools/test-boot-rom.py` with the emulator interpreter and the resulting cartridge. Repeat from fresh outputs and review the digest before adding the host to the reference lock.

## Repeat the emulator check on Linux x86-64

Run these commands from the repository root after building the cartridge and preparing an empty wheel directory. The container uses upstream's published PyBoy wheels and its replacement boot ROM.

```sh
(cd examples/boot-rom && cargo gb build)
WHEELS=$(mktemp -d)
IMAGE=python:3.13-slim-bookworm@sha256:f0fa218d5b06f9b9235024fa061cde2cb141f726de52134471053d2d9b5324a3
docker run --rm --platform linux/amd64 -v "$PWD:/rgb:ro" -v "$WHEELS:/wheels" "$IMAGE" python -m pip download --require-hashes --only-binary=:all: -d /wheels -r /rgb/tools/emulator-requirements.txt
docker run --rm --platform linux/amd64 --network none --read-only --cap-drop ALL --security-opt no-new-privileges --tmpfs /tmp:exec -v "$PWD:/rgb:ro" -v "$WHEELS:/wheels:ro" "$IMAGE" sh -ec 'python -m venv /tmp/emu && /tmp/emu/bin/pip install --no-index --find-links=/wheels --require-hashes -r /rgb/tools/emulator-requirements.txt && /tmp/emu/bin/python /rgb/tools/test-boot-rom.py /rgb/examples/boot-rom/target/rgb-boot.gbc'
```

The checked-in verification also builds a deliberately incorrect reply and damages a cartridge title. Each test must fail for the expected reason.
