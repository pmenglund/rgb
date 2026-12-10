"""Validate a private operator record and its sibling capture without publishing either."""
from hashlib import file_digest, sha256
import json
from pathlib import Path
import sys

from comparison import require
from hardware import (DEVICES, SCENES, SUMMARY_FIELDS, check_details, diagnostics,
                      first_difference, load_record)


def validate(record, directory, folder):
    device, system = record["device"], record["system"]
    require(device in DEVICES and system in SCENES, "unknown device or system")
    for key in ("model", "revision", "firmware", "startup", "reset", "alignment", "manual_steps"):
        value = record[key]
        require(isinstance(value, str) and not value.strip().startswith("<") and value.strip().lower() not in
                ("", "unknown", "pending", "unverified", "n/a", "none"), f"missing {key}")
    if device == "Chromatic":
        require(record["firmware"].lower().strip() != "fixed", "missing Chromatic firmware")
    cases = {row["id"]: row for row in diagnostics(directory, system)}
    require(record["case"] in cases, "unexpected diagnostic")
    case = cases[record["case"]]
    first = first_difference(record, case)
    name = record["capture"]
    require(isinstance(name, str) and name and Path(name).name == name and name != "..", "expected sibling capture")
    capture = folder / name
    require(not capture.is_symlink() and capture.is_file() and capture.stat().st_size > 0, "missing capture")
    with capture.open("rb") as stream:
        require(file_digest(stream, "sha256").hexdigest() == record["capture_sha256"], "wrong capture")
    return first


def summary(record, digest, first):
    check_details(record)
    candidate = {key: record[key] for key in SUMMARY_FIELDS}
    candidate.update(record_sha256=digest, first_difference=first)
    return candidate


if __name__ == "__main__":
    emit = sys.argv[3:] == ["--summary"]
    if len(sys.argv) != 3 and not emit:
        sys.exit("Usage: python3 -B tools/pocket/check-observation.py DIAGNOSTIC_DIRECTORY PRIVATE_RECORD [--summary]")
    path = Path(sys.argv[2])
    try:
        require(not path.is_symlink() and path.is_file() and path.stat().st_size <= 65536, "invalid record")
        data = path.read_bytes()
        record = load_record(data)
        directory = Path(sys.argv[1])
        first = validate(record, directory, path.parent)
        if emit:
            print(json.dumps(summary(record, sha256(data).hexdigest(), first), indent=2))
    except (ValueError, OSError, TypeError, KeyError):
        sys.exit("Invalid observation. Check required fields, deployed bytes, inputs, capture and verdict.")
    if first is not None:
        sys.exit(f"Recorded divergence at logical picture {first}.")
    if not emit:
        print("Record and capture agree with the declared verdict. Direct review is still required.")
