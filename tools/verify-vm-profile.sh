#!/bin/sh
set -eu
export RGB_PILOT_FULL_RESET=1
export CARGO_NET_OFFLINE=true
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
trap 'exit 1' HUP INT TERM
python=${RGB_EMULATOR_PYTHON:-python3}
llvm=${RGB_LLVM_BIN:-$(rustc --print sysroot)/../llvm/bin}
sh tools/check-target-toolchain.sh
RGB_REPLAY_STATE=0 sh tools/build-demo.sh "$scratch/game"
c=${RGB_GAME_C_DIR:-$scratch/reference}
if [ -z "${RGB_GAME_C_DIR:-}" ]; then sh tools/verify-reference.sh --build-game "$c"; fi
sh tools/prepare-target-workspace.sh bench-rom "$scratch/bench"
(cd "$scratch/bench/examples/bench-rom" && CARGO_TARGET_DIR="$scratch/bench/target" cargo gb build)
cmp "$scratch/bench/Cargo.lock" examples/bench-rom/Cargo.lock
bench="$scratch/bench/examples/bench-rom/target"
python3 tools/benchmark-symbols.py "$llvm" "$bench/rgb-bench-rom.elf" "$bench/symbols.json"
for run in first second; do
    "$python" tools/profile-vm.py "$llvm" "$scratch/game" "$c" "$bench" "$scratch/$run.json"
done
cmp "$scratch/first.json" "$scratch/second.json"
# The C linker produces different cartridge hashes on the two supported hosts.
# profile-vm checks the actual hash against B02 before any comparisons.
jq -en --slurpfile actual "$scratch/first.json" --slurpfile known docs/journal/B02/profile.json \
    '($actual[0] | del(.c.rom_sha256)) == ($known[0] | del(.c.rom_sha256))' >/dev/null
"$python" tools/profile-controls.py "$scratch/controls" "$llvm" "$scratch/controls.json"
cmp "$scratch/controls.json" docs/journal/B02/profile-controls.json
echo "Production and intrinsic profiles reproduced twice. Both diagnostic control builds matched."
