"""Exercise the snapshot reader and published inspection records in offline host CI."""
import hashlib
import json
from pathlib import Path
from types import SimpleNamespace

from frame_png import read_inspection
from game_inspection import read_state, validate

ROOT = Path(__file__).resolve().parent.parent
layout = json.loads((ROOT / "examples/pressure-plate-rom/inspect-fields.json").read_text())
base = 0xc000
layout.update(address=base, rom_sha256="test")
validate(layout)
gb = SimpleNamespace(memory=bytearray(0x10000), frame_count=7)
assert read_state(gb, layout) is None

# A half-written inactive slot must never leak into the selected update.
gb.memory[base:base + 11] = bytes([0xa1, 0, 0, 7, 0xff, 0xff, 0xff, 0xff, 6, 8, 0])
assert read_state(gb, layout)["state"] == dict(game_update=65535, player_x=6, player_y=8, door_open=False)
gb.memory[base + 4:base + 6] = bytes([9, 1])
gb.memory[base] = 0xa0
assert read_state(gb, layout)["state"] == dict(game_update=0, player_x=7, player_y=9, door_open=True)

for case in ("control", "skipped-redraw"):
    path = ROOT / "docs/journal/P05" / case
    record = json.loads((path / "observation.json").read_text())
    png = (path / record["screen"]).read_bytes()
    assert read_inspection(png) == {k: record[k] for k in ("rom_sha256", "emulator_frame", "state")}
    assert hashlib.sha256(png).hexdigest() == record["screen_sha256"]
print("Inspection slot selection, counter rollover and paired evidence verified.")
