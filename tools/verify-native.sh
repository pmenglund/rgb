#!/bin/sh
set -eu
oracle=${RGB_ORACLE_DIR:-target/v03/oracle}
evidence=${RGB_EVIDENCE_DIR:-target/v03}
mkdir -p "$evidence"
if [ -z "${RGB_ORACLE_DIR:-}" ]; then
    sh tools/verify-reference.sh --build-oracle "$oracle"
fi
sh tools/check-target-toolchain.sh
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
trap 'exit 1' HUP INT TERM
sh tools/prepare-target-workspace.sh native-rom "$scratch"
(cd "$scratch/examples/native-rom" && CARGO_NET_OFFLINE=true CARGO_TARGET_DIR="$scratch/target" cargo gb build)
cmp examples/native-rom/Cargo.lock "$scratch/Cargo.lock"
llvm=${RGB_LLVM_BIN:-$(rustc --print sysroot)/../llvm/bin}
python=${RGB_EMULATOR_PYTHON:-python3}
"$python" tools/test-native-parity.py "$oracle" "$scratch/examples/native-rom/target" "$llvm" "$evidence/native.json"
"$python" tools/gbvm-coverage.py --require-complete --native "$evidence/native.json" > "$evidence/coverage.json"
cmp "$evidence/coverage.json" docs/journal/V03/coverage.json
"$python" tools/native-memory.py native "$scratch/examples/native-rom/target" "$llvm" > "$scratch/native-memory.json"
cmp "$scratch/native-memory.json" "docs/journal/$(cat reference/extended-revision)/native-memory.json"
cp "$scratch/native-memory.json" "$evidence/"
