"""Measure Ember Vault after rgb build and rgb test. Write JSON to stdout."""
# SPDX-License-Identifier: MIT
from hashlib import sha256
import io
import json
from pathlib import Path
import sys

from pyboy import PyBoy

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools"))
from frame_png import read_inspection
from game_inspection import load_layout, read_state


def measure(game, scenario="smoke"):
    target = game / "target"
    path = target / "inspection/ember-vault.gb"
    rom = path.read_bytes()
    layout = load_layout(path.with_suffix(".inspect.json"), rom)
    script = (game / "tests" / (scenario + ".json")).read_bytes()
    result = {
        "production_sha256": sha256((target / "cartridge/ember-vault.gb").read_bytes()).hexdigest(),
        "inspection_sha256": sha256(rom).hexdigest(),
        "script_sha256": sha256(script).hexdigest(),
        "steps": [],
    }
    gb = PyBoy(io.BytesIO(rom), window="null", sound_emulated=False, log_level="ERROR",
               color_palette=(0xffffff, 0xaaaaaa, 0x555555, 0))
    try:
        for _ in range(600):
            gb.tick()
            previous = read_state(gb, layout)
            if previous:
                break
        else:
            raise ValueError("inspection never became available")
        result["boot_frame"] = gb.frame_count
        held = set()
        for i, step in enumerate(json.loads(script), 1):
            keys = set(step.get("buttons", []))
            for key in sorted(held - keys):
                gb.button_release(key)
            for key in sorted(keys - held):
                gb.button_press(key)
            held = keys
            unavailable = repeated = 0
            for _ in range(step["frames"]):
                gb.tick()
                record = read_state(gb, layout)
                if record is None:
                    unavailable += 1
                elif previous and record["state"]["game_update"] == previous["state"]["game_update"]:
                    repeated += 1
                previous = record
            if record is None:
                raise ValueError(f"step {i} ends during a load")
            row = dict(step=i, frames=step["frames"], buttons=sorted(keys),
                       unavailable=unavailable, repeated=repeated, frame=gb.frame_count,
                       state=record["state"], oam=list(gb.memory[0xfe00:0xfe08]))
            if "screenshot" in step:
                name = step["screenshot"] + ".png"
                data = (target / "tests" / scenario / name).read_bytes()
                if read_inspection(data) != record:
                    raise ValueError(f"{name} belongs to another replay")
                row.update(capture=name, sha256=sha256(data).hexdigest())
            result["steps"].append(row)
        result["ticks_after_boot"] = gb.frame_count - result["boot_frame"]
        return result
    finally:
        gb.stop(save=False)


if __name__ == "__main__":
    print(json.dumps(measure(Path(sys.argv[1])), indent=2))
