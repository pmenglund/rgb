"""Repeat the key pickup with three drawing strategies in a disposable game."""
# SPDX-License-Identifier: MIT
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from observe import measure

RGB = Path(__file__).resolve().parents[3] / "tools/rgb"


def run(game):
    def command(*args):
        subprocess.run([RGB, *args], cwd=game.parent if args[0] == "new" else game,
                       stdout=sys.stderr, check=True)

    command("new", "--template", "dungeon", game)
    code = game / "src/game.rs"
    sdk = game / "crates/rgb-game/src/lib.rs"
    source, library = code.read_text(), sdk.read_text()
    pickup = "self.key = true;\n                    self.redraw = Redraw::Tiles;"
    dirty = "old[0] == 0 || old[i] != next[i]"
    if source.count(pickup) != 1 or library.count(dirty) != 1:
        raise ValueError("review the drawing strategies before repeating this measurement")
    # A dedicated timing experiment, with the same 112-tick pickup window for
    # every variant. Also run the unmodified smoke test to expose any drift.
    steps = [{"frames": 4}, {"buttons": ["right"], "frames": 86}, {"frames": 4},
             {"buttons": ["left"], "frames": 147}, {"frames": 8,
              "expect": {"room_id": 1, "has_key": False, "hits": 0}},
             {"buttons": ["left"], "frames": 112,
              "expect": {"room_id": 1, "has_key": True, "hits": 0}}]
    script = game / "tests/pickup.json"
    script.write_text(json.dumps(steps))
    results = {}
    for name, redraw, cache in (("room", True, False), ("tiles", False, False),
                                ("tiles_and_sprite_cache", False, True)):
        code.write_text(source.replace(pickup, pickup.replace("Tiles", "Room")) if redraw else source)
        sdk.write_text(library if cache else library.replace(dirty, "true").replace("let old =", "let _old ="))
        command("build")
        smoke = subprocess.run([RGB, "test", "tests/smoke.json"], cwd=game,
                               capture_output=True, text=True)
        status = "pass"
        if smoke.returncode:
            status = smoke.stderr.strip().splitlines()[-1]
            if cache or not status.startswith("FAIL tests/smoke.json: step "):
                raise ValueError(smoke.stderr)
        command("test", script)
        trace = measure(game, "pickup")
        results[name] = {k: v for k, v in trace.items() if k != "steps"}
        results[name]["smoke"] = status
        results[name]["leg"] = trace["steps"][-1]
    return results


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        print(json.dumps(run(Path(directory).resolve() / "ember-vault"), indent=2))
