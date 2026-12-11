"""Verify the generated descriptor, slot bytes and VBlank commits independently."""
from hashlib import sha256
import json
import os
from pathlib import Path
import sys

from jsonschema import Draft202012Validator
from inspection_inputs import identities

out = Path(sys.argv[1])
fixtures = Path(os.environ["RGB_POCKET_FIXTURES"]) / "inspection"
validator = Draft202012Validator(json.loads(Path("compatibility/rgb-pocket/contracts.schema.json").read_text()))
manifest = json.loads((fixtures / "manifest.json").read_text())
if [entry["role"] for entry in manifest] != ["ordinary", "named", "faulty", "extended"]:
    raise ValueError("missing or ambiguous inspection fixtures")
if manifest[0]["build_inputs"] != identities():
    raise ValueError("stale inspection fixtures, rebuild in the target shell")
if manifest[0]["inspection_symbol"] or manifest[0]["rom_sha256"] != sha256((fixtures.parent / "pressure-plate.gb").read_bytes()).hexdigest():
    raise ValueError("unexpected ordinary build")
report = {}
for role in ("named", "faulty", "extended"):
    layout = json.loads((fixtures / f"{role}.inspect.json").read_text())
    validator.validate(layout)
    base, size = layout["address"], layout["slot_size"]
    if role == "named":
        original = layout
    elif role == "extended":
        offset = original["slot_size"]
        clock = dict(name="clock", fields=[dict(name="tick", type="u16le", offset=offset)])
        if size != offset + 2 or layout["objects"] != [*original["objects"], clock]:
            raise ValueError("relocated starter must append clock.tick to the named layout")
    rows = json.loads((out / f"{role}.json").read_text())
    rows = rows[-52:]
    if len(rows) != 52:
        raise ValueError("missing gameplay frames")
    lines = []
    for tick, row in enumerate(rows):
        writes = row["writes"]
        game = row["game"]
        if len(writes) != size + 1 or row["tick"] != tick or game["game_update"] != tick:
            raise ValueError(f"unexpected publication at {tick}")
        slot = tick % 2
        expected = [*range(base + 1 + size * slot, base + 1 + size * (slot + 1)), base]
        if [w["address"] for w in writes] != expected or writes[-1]["byte"] != 0xa0 | slot:
            raise ValueError("expected slot bytes followed by exactly one commit")
        if any(w["mode"] != 1 or w["frame"] != row["frame"] or not 0 < row["cycle"] - w["cycle"] <= 4560 for w in writes):
            raise ValueError("publication outside the picture's VBlank")
        lines.append(writes[-1]["line"])
        values = game["objects"]
        payload = bytes(w["byte"] for w in writes[:-1])
        if int.from_bytes(payload[:2], "little") != tick:
            raise ValueError("counter bytes differ")
        for obj in layout["objects"]:
            for field in obj["fields"]:
                offset, kind = field["offset"], field["type"]
                count = 2 if kind == "u16le" else 1
                value = int.from_bytes(payload[offset:offset+count], "little")
                decoded = values[obj["name"]][field["name"]]
                if decoded["type"] != kind or decoded["value"] != value:
                    raise ValueError("decoded field differs from trace")
    first = next(r for r in rows if r["game"]["objects"]["door"]["open"]["value"])
    if first["tick"] != 14:
        raise ValueError("first open frame changed")
    replay = json.loads((out / role / "replay.json").read_text())
    validator.validate(replay)
    for checkpoint in replay["checkpoints"]:
        validator.validate(json.loads((out / role / checkpoint["observation"]).read_text()))
    report[role] = dict(frames=len(rows), first_open_frame=first["frame"], first_open_cycle=first["cycle"],
                        first_open_rgb=first["rgb"], commit_lines=[min(lines), max(lines)],
                        trace_sha256=sha256((out / f"{role}.json").read_bytes()).hexdigest())
(out / "summary.json").write_text(json.dumps(report, indent=2) + "\n")
print("Verified all 156 publications, paired histories, the extended field and both P05 door appearances.")
