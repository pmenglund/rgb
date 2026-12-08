#!/bin/sh
set -eu
python=${RGB_EMULATOR_PYTHON:-python3}
evidence=${RGB_EVIDENCE_DIR:-target/b02}
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
trap 'exit 1' HUP INT TERM
sh tools/check-target-toolchain.sh
"$python" -c 'import runpy; runpy.run_path("tools/test-boot-rom.py")["check_emulator"]()'
llvm=${RGB_LLVM_BIN:-$(rustc --print sysroot)/../llvm/bin}
mkdir -p "$evidence"
sh tools/prepare-target-workspace.sh bench-rom "$scratch/bench"
(cd "$scratch/bench/examples/bench-rom" && CARGO_NET_OFFLINE=true CARGO_TARGET_DIR="$scratch/bench/target" cargo gb build)
cmp "$scratch/bench/Cargo.lock" examples/bench-rom/Cargo.lock
build="$scratch/bench/examples/bench-rom/target"
python3 tools/benchmark-symbols.py "$llvm" "$build/rgb-bench-rom.elf" "$build/symbols.json"
"$python" tools/benchmark-target.py "$build" "$evidence/intrinsic.json"

c=${RGB_GAME_C_DIR:-$scratch/game-c}
if [ -z "${RGB_GAME_C_DIR:-}" ]; then sh tools/verify-reference.sh --build-game "$c"; fi
RGB_REPLAY_STATE=0 sh tools/build-demo.sh "$scratch/game-rust"
"$python" tools/benchmark-demo.py "$c" "$scratch/game-rust" "$evidence/demo.json"
python3 tools/assess-viability.py --show-cycles "$evidence/demo.json" "$evidence/intrinsic.json" "$evidence/report.json"
journal=docs/journal/B02
cmp "$evidence/intrinsic.json" "$journal/intrinsic.json"
expected_demo="$journal/demo.json"
expected_report="$journal/report.json"
if [ "${RGB_PILOT_FULL_RESET:-0}" != 1 ]; then
    expected_demo="$scratch/current-demo.json"
    expected_report="$scratch/current-report.json"
    jq --slurpfile launch "$journal/script-launch.json" '.rust = $launch[0].measured_rust' \
        "$journal/demo.json" > "$expected_demo"
    python3 tools/assess-viability.py "$expected_demo" "$journal/intrinsic.json" "$expected_report" >/dev/null
fi
cmp "$evidence/report.json" "$expected_report"
python3 tools/assess-viability.py "$journal/demo.json" "$journal/intrinsic.json" "$scratch/published.json" >/dev/null
cmp "$scratch/published.json" "$journal/report.json"
jq -en --slurpfile observed "$evidence/demo.json" --slurpfile known "$expected_demo" '
    ($observed[0].rust == $known[0].rust) and any($known[0].c_builds[]; . == $observed[0].c)' >/dev/null

# Both faults must fail on the relevant guard before recording timing.
python3 - "$build" <<'PY'
import json, sys
from pathlib import Path
d=Path(sys.argv[1])
p=d/'rgb-bench-rom.gb'; b=bytearray(p.read_bytes())
b[json.loads((d/'symbols.json').read_text())['_COPY']] ^= 1
p.write_bytes(b)
PY
if "$python" tools/benchmark-target.py "$build" "$scratch/invalid.json" > "$scratch/reason" 2>&1; then exit 1; fi
grep -F 'ValueError: linked workload differs from B01: copy_eight_words' "$scratch/reason"
python3 - "$scratch/game-rust/lantern-room.gb" <<'PY'
import sys
from pathlib import Path
p=Path(sys.argv[1]); b=bytearray(p.read_bytes())
b[b.index(bytes.fromhex('f044fe9030faf044fe9038fa')) + 3] ^= 1
p.write_bytes(b)
PY
if "$python" -c 'import runpy,sys; from pathlib import Path; runpy.run_path("tools/benchmark-demo.py")["configuration"](Path(sys.argv[1]),True)' "$scratch/game-rust" > "$scratch/reason" 2>&1; then exit 1; fi
grep -F 'ValueError: unrecognized Rust LCD polling loops' "$scratch/reason"
echo "Measurements and fault controls reproduced. Local performance verdict: $(jq -r .local_performance "$evidence/report.json")."
