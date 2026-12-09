"""Validate a private operator record and its sibling capture without publishing either."""
from hashlib import file_digest
import json
from pathlib import Path
import sys

from comparison import require
from hardware import diagnostics, SCENES


def validate(record, directory, folder):
    device, system = record["device"], record["system"]
    require(device in ("Chromatic", "Nintendo") and system in SCENES, "unknown device or system")
    for key in ("model", "revision", "firmware", "startup", "reset", "alignment", "manual_steps"):
        value = record[key]
        require(isinstance(value, str) and not value.strip().startswith("<") and value.strip().lower() not in
                ("", "unknown", "pending", "unverified", "n/a", "none"), f"missing {key}")
    if device == "Chromatic":
        require(record["firmware"].lower().strip() != "fixed", "missing Chromatic firmware")
    require(record["input_method"] in ("physical", "injected"), "unknown button source")
    cases = {row["id"]: row for row in diagnostics(directory, system)}
    require(record["case"] in cases, "unexpected diagnostic")
    case = cases[record["case"]]
    require(record["readback_sha256"] == case["rom_sha256"], "wrong deployed ROM")
    masks = record["inputs"]
    require(masks == case["inputs"] and all(type(m) is int for m in masks), "input trace differs")
    name = record["capture"]
    require(isinstance(name, str) and name and Path(name).name == name and name != "..", "expected sibling capture")
    capture = folder / name
    require(not capture.is_symlink() and capture.is_file() and capture.stat().st_size > 0, "missing capture")
    with capture.open("rb") as stream:
        require(file_digest(stream, "sha256").hexdigest() == record["capture_sha256"], "wrong capture")
    # The operator labels one visible state per logical picture starting at two.
    observed = record["states"]
    require(isinstance(observed, list) and len(observed) == len(masks) - 1 and
            all(type(v) is int and v in (0, 1) for v in observed), "missing or invalid scene states")
    expected = [frame % 2 if case["id"] == "interrupts" else masks[frame - 2]
                for frame in range(2, len(masks) + 1)]
    first = next((i for i, pair in enumerate(zip(observed, expected), 2) if pair[0] != pair[1]), None)
    require(record["verdict"] == ("pass" if first is None else "fail"), "verdict disagrees with observations")
    return first


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("Usage: python3 -B tools/pocket/check-observation.py DIAGNOSTIC_DIRECTORY PRIVATE_RECORD")
    path = Path(sys.argv[2])
    try:
        require(not path.is_symlink() and path.is_file() and path.stat().st_size <= 65536, "invalid record")
        first = validate(json.loads(path.read_bytes()), Path(sys.argv[1]), path.parent)
    except (ValueError, OSError, TypeError, KeyError):
        sys.exit("Invalid observation. Check required fields, deployed bytes, inputs, capture and verdict.")
    if first is not None:
        sys.exit(f"Recorded divergence at logical picture {first}.")
    print("Record and capture agree with the declared verdict. Direct review is still required.")
