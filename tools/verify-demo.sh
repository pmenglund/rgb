#!/bin/sh
set -eu
python=${RGB_EMULATOR_PYTHON:-python3}
evidence=${RGB_EVIDENCE_DIR:-target/p01}
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
trap 'exit 1' HUP INT TERM
mkdir -p "$evidence"
golden=docs/journal/P01/comparison.json
if [ "${RGB_PILOT_FULL_RESET:-0}" != 1 ]; then
    jq --slurpfile launch docs/journal/B02/script-launch.json \
        '.rust = $launch[0].replay | .production.rust = $launch[0].production' \
        "$golden" > "$scratch/current.json"
    golden="$scratch/current.json"
fi
for run in first repeat; do
    dir="$scratch/$run"
    mkdir -p "$dir"
    cbuild=${RGB_DEMO_C_DIR:-$dir/c}
    if [ -z "${RGB_DEMO_C_DIR:-}" ]; then
        sh tools/verify-reference.sh --build-demo "$cbuild"
    fi
    RGB_REPLAY_STATE=1 sh tools/build-demo.sh "$dir/rust"
    "$python" tools/test-demo.py "$cbuild" "$dir/rust" "$dir/report.json" --capture "$dir/lantern.png"
    jq -en --slurpfile g "$golden" --slurpfile r "$dir/report.json" '
        $r[0] as $r | $g[0] as $g | $r.frames == $g.frames and $r.rust == $g.rust and
        any($g.c_builds[]; . == $r.c)' >/dev/null
    cmp "$dir/lantern.png" docs/journal/P01/lit-lantern.png
done
cmp "$scratch/first/report.json" "$scratch/repeat/report.json"
cmp "$scratch/first/rust/lantern-room.gb" "$scratch/repeat/rust/lantern-room.gb"

# Replay production ROMs with only controller, display and IRQ observations.
game_c=${RGB_GAME_C_DIR:-$scratch/game-c}
if [ -z "${RGB_GAME_C_DIR:-}" ]; then
    sh tools/verify-reference.sh --build-game "$game_c"
fi
RGB_REPLAY_STATE=0 sh tools/build-demo.sh "$scratch/game-rust"
"$python" tools/test-demo.py "$game_c" "$scratch/game-rust" "$scratch/game.json" --production --capture "$scratch/game.png"
jq -en --slurpfile g "$golden" --slurpfile r "$scratch/game.json" '
    $r[0] as $r | $g[0] as $g |
    $r.frames == ($g.frames | map(.state = null)) and $r.rust == $g.production.rust and
    any($g.production.c_builds[]; . == $r.c)' >/dev/null
cmp "$scratch/game.png" docs/journal/P01/lit-lantern.png

sh tools/prepare-target-workspace.sh demo-rom "$scratch/fault"
for fault in collision pillar script; do
    python3 - "$scratch/fault" "$fault" <<'PY'
from pathlib import Path
import json,sys
w=Path(sys.argv[1])
source=w/'examples/demo-rom/src/lib.rs'
source.write_bytes(Path('examples/demo-rom/src/lib.rs').read_bytes())
if sys.argv[2] in ('collision','pillar'):
    text=source.read_text()
    guard=' || next == (LANTERN_X, LANTERN_Y)' if sys.argv[2]=='collision' else ' | 7'
    if text.count(guard)!=1: raise SystemExit("cannot identify object collision guard")
    source.write_text(text.replace(guard,''))
else:
    spec=w/'demo/room.json'
    data=json.loads(spec.read_text())
    data['script']=data['script'].replace('1400020000','1400010000')
    spec.write_text(json.dumps(data))
PY
    RGB_REPLAY_STATE=1 sh tools/build-demo.sh "$scratch/bad" "$scratch/fault"
    if "$python" tools/test-demo.py "$cbuild" "$scratch/bad" "$scratch/bad.json" > "$scratch/reject" 2>&1; then
        echo "Faulty $fault game passed" >&2
        exit 1
    fi
    case "$fault" in
        collision) reason='game state differs on frame 36' ;;
        pillar) reason='game state differs on frame 63' ;;
        script) reason='linked lantern script differs from the canonical bytecode' ;;
    esac
    grep -F "ValueError: $reason" "$scratch/reject"
done
mkdir -p "$evidence/rust"
cp "$scratch/game-rust/lantern-room.gb" "$scratch/game-rust/layout.json" "$scratch/game-rust/lantern-room.elf" "$evidence/rust/"
cp "$scratch/game.json" "$evidence/production.json"
cp "$scratch/first/report.json" "$scratch/first/lantern.png" "$evidence/"
echo "Lantern Room passed its gameplay replay on both cartridges."
