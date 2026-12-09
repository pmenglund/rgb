"""Validate the RP00 example records with a local Draft 2020-12 validator."""
from copy import deepcopy
from hashlib import sha256
from itertools import pairwise
import json
from pathlib import Path

try:
    from jsonschema import Draft202012Validator, ValidationError
except ImportError:
    raise SystemExit("Pocket contract tests require jsonschema==4.25.1 in the active Python environment")


def check_descriptor(layout):
    size = layout["slot_size"]
    if layout["address"] + 1 + 2 * size > 0xd000:
        raise ValueError("slots extend beyond fixed WRAM")
    used = set()

    def reserve(field):
        offset = field["offset"]
        width = 2 if field["type"] == "u16le" else 1
        span = range(offset, offset + width)
        if offset + width > size or used.intersection(span):
            raise ValueError("overlapping or out-of-bounds inspection field")
        used.update(span)

    reserve(layout["game_update"])
    objects = set()
    for obj in layout["objects"]:
        if obj["name"] in objects:
            raise ValueError("duplicate object")
        objects.add(obj["name"])
        names = set()
        for field in obj["fields"]:
            if field["name"] in names:
                raise ValueError("duplicate field")
            names.add(field["name"])
            reserve(field)


def check_replay(replay):
    for before, after in pairwise(replay["inputs"]):
        if before["cycle"] >= after["cycle"] or before["boundary"] > after["boundary"]:
            raise ValueError("replay inputs out of order")


def reject(record, check):
    try:
        validator.validate(record)
        check(record)
    except (ValueError, ValidationError):
        return
    raise ValueError(f"invalid contract accepted: {record}")


root = Path("compatibility/rgb-pocket")
schema = json.loads((root / "contracts.schema.json").read_text())
Draft202012Validator.check_schema(schema)
validator = Draft202012Validator(schema)
examples = {}
for name in ("production", "named.inspect", "observation", "replay", "failure"):
    record = json.loads((root / f"{name}.json").read_text())
    validator.validate(record)
    if validator.is_valid({**record, "version": 999}):
        raise ValueError(f"{name} accepts unknown versions")
    examples[name] = record

layout = examples["named.inspect"]
check_descriptor(layout)
reject({**layout, "address": 53240, "slot_size": 255}, check_descriptor)
for change in ({"type": "u16le", "offset": 254}, {"offset": 0}, {"name": "y"}):
    bad = deepcopy(layout)
    bad["objects"][0]["fields"][0].update(change)
    reject(bad, check_descriptor)
bad = deepcopy(layout)
bad["objects"][1]["name"] = "player"
reject(bad, check_descriptor)
replay = examples["replay"]
check_replay(replay)
reject({**replay, "inputs": replay["inputs"][::-1]}, check_replay)

digest = sha256((root / "named.inspect.json").read_bytes()).hexdigest()
for name in ("replay", "observation"):
    record = examples[name]
    validator.validate({**record, "system": "CGB", "startup_profile": "cgb-entry-v1"})
    reject({**record, "system": "CGB"}, lambda _: None)
    if record["descriptor_sha256"] != digest or record["rom_sha256"] != examples["named.inspect"]["rom_sha256"]:
        raise ValueError(f"{name} identity differs from the example descriptor")
observation = examples["observation"]
machine = observation["machine"]
redacted = {k: v for k, v in machine.items() if k != "mapped_memory"}
validator.validate({**observation, "machine": {**redacted, "memory_sha256": "a"*64}})
for bad in (redacted, {**machine, "memory_sha256": "a"*64}, {**redacted, "memory_sha256": "invalid"}):
    reject({**observation, "machine": bad}, lambda _: None)
checkpoint = examples["replay"]["checkpoints"][0]
if any(checkpoint[key] != observation[key] for key in ("frame", "cycle")):
    raise ValueError("checkpoint and observation disagree")
observation["game"] = {"available": False, "reason": "absent_publication"}
validator.validate(observation)
observation["frame"] = 0
if validator.is_valid(observation):
    raise ValueError("a capture must identify a completed frame")
print("Pocket contract examples and rejection checks passed.")
