#!/bin/sh
# Run from RGB's root with a checkout of the pinned compiler and its submodules.
set -eu
src=$(cd "${1:?supply the rust-z80 source checkout}" && pwd -P)
lock=reference/rust-target.json
rust_rev=$(jq -er .rust.commit "$lock")
llvm_rev=$(jq -er .llvm.commit "$lock")
stage0=$(sed -n 's/^compiler_git_commit_hash=//p' "$src/src/stage0")
if [ "$stage0" != "$(jq -er .rust.stage0_commit "$lock")" ] ||
   [ "$(git -C "$src" rev-parse HEAD)" != "$rust_rev" ] ||
   [ "$(git -C "$src/src/llvm-project" rev-parse HEAD)" != "$llvm_rev" ]; then
    echo "Compiler checkout differs from reference/rust-target.json." >&2
    exit 1
fi
if [ -n "$(git -C "$src" status --porcelain --untracked-files=all --ignore-submodules=none)" ]; then
    echo "Build from a clean compiler checkout." >&2
    exit 1
fi
git -C "$src" submodule foreach --quiet --recursive 'test -z "$(git status --porcelain --untracked-files=all --ignore-submodules=none)"'

host=$(rustc -vV | sed -n 's/^host: //p')
case "$host" in
    aarch64-apple-darwin) backend=AArch64 ;;
    x86_64-unknown-linux-gnu) backend=X86 ;;
    *) echo "Unsupported bootstrap host: $host" >&2; exit 1 ;;
esac

# Keep the upstream configuration intact. Build the native host libraries for
# Cargo build scripts and proc macros alongside the bare-metal target library.
config=$(mktemp -d)
trap 'rm -rf "$config"' EXIT
trap 'exit 1' HUP INT TERM
cat > "$config/bootstrap.toml" <<EOF
[llvm]
download-ci-llvm = false
targets = "$backend;Z80"
experimental-targets = "Z80"
link-jobs = 2
[rust]
deny-warnings = false
download-rustc = false
lld = true
channel = "nightly"
[build]
submodules = false
docs = false
locked-deps = true
extended = false
target = ["$host", "sm83-nintendo-none-elf"]
[target.sm83-nintendo-none-elf]
optimized-compiler-builtins = false
rustflags = ["-Cllvm-args=-z80-warn-stack-align-padding=0"]
EOF
(cd "$src" && python3 x.py build --config "$config/bootstrap.toml" --stage 1 \
    --jobs "${RGB_BUILD_JOBS:-4}" --target "$host,sm83-nintendo-none-elf" library)
sysroot="$src/build/$host/stage1"
(
    cd "$sysroot"
    tools="lib/rustlib/$host/bin"
    shasum -a 256 bin/rustc lib/librustc_driver-* "$tools/gcc-ld/ld.lld" "$tools/rust-lld" "$tools/llvm-ar" > "$config/checksums"
)
jq -n --arg rust "$rust_rev" --arg llvm "$llvm_rev" --rawfile checksums "$config/checksums" \
    '{rust:$rust,llvm:$llvm,checksums:$checksums}' > "$sysroot/rgb-toolchain.json"
printf 'Built compiler: %s/build/%s/stage1/bin/rustc\n' "$src" "$host"
