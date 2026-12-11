"""Prepare a local comparison sheet. No camera, cartridge or CLI operations."""
from hashlib import sha256
import json
from pathlib import Path
import plistlib
import re
import shutil
import subprocess
import sys
from xml.parsers.expat import ExpatError

from comparison import require


RECORDS = Path(__file__).resolve().parents[2] / "compatibility/rgb-pocket"
SCENES = {"DMG": ("sprites", "window", "interrupts", "banks"),
          "CGB": ("palette", "graphics")}
DEVICES = ("Chromatic", "Nintendo")
SUMMARY_FIELDS = ("device system case model revision firmware input_method inputs readback_sha256 "
                  "capture_sha256 states verdict").split()
CANDIDATE = re.compile(r"chromatic|modretro|game ?boy|nintendo|capture", re.I)


def usb_candidate(data):
    root = plistlib.loads(data)
    queue = [root] if isinstance(root, dict) else root
    if not isinstance(queue, list) or not queue:
        raise ValueError("missing USB inventory")
    while queue:
        node = queue.pop()
        queue.extend(node.get("IORegistryEntryChildren", []))
        if any(CANDIDATE.search(str(node.get(k, ""))) for k in
               ("USB Product Name", "USB Vendor Name", "IORegistryEntryName")):
            return True
    return False


def camera_candidate(data):
    return any(CANDIDATE.search(item["_name"]) for item in json.loads(data)["SPCameraDataType"])


def inventory(command, detect):
    try:
        data = subprocess.check_output(command, timeout=20, stderr=subprocess.DEVNULL)
        return "candidate" if detect(data) else "none_recognized"
    except (OSError, subprocess.SubprocessError, ExpatError, ValueError,
            KeyError, TypeError, AttributeError):
        return "unavailable"


def diagnostics(directory, system):
    stem = system.lower()
    manifest = (RECORDS / (stem + ".json")).read_bytes()
    index = json.loads((RECORDS / (stem + "-results/dashboard.json")).read_bytes())
    if index["system"] != system or sha256(manifest).hexdigest() != index["manifest"]:
        raise ValueError(f"{system} dashboard and manifest disagree")
    cases = [c for c in json.loads(manifest)["cases"] if c["kind"] == "diagnostic"]
    if sorted(c["id"] for c in cases) != sorted(SCENES[system]):
        raise ValueError(f"unexpected {system} diagnostic set")
    rows = []
    evidence = {entry["id"]: entry for entry in index["cases"]}
    for case in cases:
        name = case["id"]
        path = directory / (name + "-regular.gb")
        if path.is_symlink() or not path.is_file() or path.stat().st_size > 131072:
            raise ValueError(f"missing or invalid regular cartridge for {name}")
        digest = sha256(path.read_bytes()).hexdigest()
        if digest != case["regular_sha256"]:
            raise ValueError(f"wrong regular cartridge for {name}")
        reference = f"{stem}-results/{name}.json"
        data = (RECORDS / reference).read_bytes()
        if (sha256(data).hexdigest() != evidence[name]["sha256"]
                or json.loads(data)["case"] != {**case, "system": system}):
            raise ValueError(f"wrong comparison evidence for {name}")
        rows.append(dict(id=name, rom_sha256=digest, inputs=case["inputs"],
                         reference=reference, reference_sha256=evidence[name]["sha256"]))
    return rows


def first_difference(record, case):
    """Compare a regular cartridge's visible states starting at logical picture two."""
    require(record["readback_sha256"] == case["rom_sha256"], "wrong deployed ROM")
    masks = record["inputs"]
    require(masks == case["inputs"] and all(type(m) is int for m in masks), "input trace differs")
    require(record["input_method"] in ("physical", "injected"), "unknown button source")
    observed = record["states"]
    require(isinstance(observed, list) and len(observed) == len(masks) - 1 and
            all(type(v) is int and v in (0, 1) for v in observed), "missing or invalid scene states")
    expected = [frame % 2 if case["id"] == "interrupts" else masks[frame - 2]
                for frame in range(2, len(masks) + 1)]
    first = next((i for i, pair in enumerate(zip(observed, expected), 2) if pair[0] != pair[1]), None)
    require(record["verdict"] == ("pass" if first is None else "fail"), "verdict disagrees with observations")
    return first


def load_record(data):
    def unique(pairs):
        values = dict(pairs)
        require(len(values) == len(pairs), "duplicate observation field")
        return values

    return json.loads(data, object_pairs_hook=unique)


def check_details(record):
    for key in ("model", "revision", "firmware"):
        value = record[key]
        require(isinstance(value, str) and re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9 ._()+-]{0,63}", value)
                and value.lower().strip() not in ("unknown", "pending", "unverified", "none"),
                "invalid device detail")
    require(record["device"] != "Chromatic" or record["firmware"].lower().strip() != "fixed", "missing firmware")


def validate_summary(record, system, device, case):
    fields = set(SUMMARY_FIELDS) | {"record_sha256", "first_difference"}
    require(isinstance(record, dict) and set(record) == fields, "unexpected observation fields")
    require((record["system"], record["device"], record["case"]) == (system, device, case["id"]),
            "wrong device, system or case")
    check_details(record)
    for key in ("capture_sha256", "record_sha256"):
        require(isinstance(record[key], str) and re.fullmatch("[0-9a-f]{64}", record[key]), "wrong digest")
    first = first_difference(record, case)
    require(record["first_difference"] == first and type(record["first_difference"]) is type(first),
            "wrong first differing picture")


def reviewed_observations():
    """Only read reviewed summaries. Never follow a private path or open a capture."""
    folder = RECORDS / "observations"
    require(not folder.is_symlink(), "linked observations directory")
    if not folder.exists():
        return {}
    allowed = {}
    for system, names in SCENES.items():
        plan = json.loads((RECORDS / (system.lower() + ".json")).read_bytes())
        for case in plan["cases"]:
            if case["id"] in names and case["kind"] == "diagnostic":
                for device in DEVICES:
                    filename = f'{system.lower()}-{device.lower()}-{case["id"]}.json'
                    allowed[filename] = (system, device, case)
    records = {}
    for path in sorted(folder.iterdir()):
        require(path.name in allowed and not path.is_symlink() and path.is_file()
                and path.stat().st_size <= 8192, "invalid observation file")
        system, device, case = allowed[path.name]
        record = load_record(path.read_bytes())
        validate_summary(record, system, device, dict(id=case["id"], inputs=case["inputs"],
                                                      rom_sha256=case["regular_sha256"]))
        records[system, device, case["id"]] = record
    return records


def device_rows(scenes, records):
    for system, cases in scenes.items():
        for device in DEVICES:
            observations = {}
            identities = set()
            status = "pending"
            for case in cases:
                name = case["id"]
                record = records.get((system, device, name))
                if record is None:
                    continue
                identities.add(tuple(record[key] for key in ("model", "revision", "firmware", "input_method")))
                observations[name] = dict(verdict=record["verdict"], record_sha256=record["record_sha256"],
                                          evidence=f"{system.lower()}-results/{name}-{device.lower()}.json")
                if record["verdict"] == "fail":
                    status = "fail"
            if status != "fail" and len(observations) == len(cases) and len(identities) == 1:
                status = "pass"
            yield dict(device=device, system=system, status=status, observation=observations or None)


def device_table(rows):
    lines = ["| Device | Mode | Reviewed diagnostics | Result |", "| --- | --- | --- | --- |"]
    for row in rows:
        system = row["system"]
        count = len(row["observation"] or {})
        mode = f"[{system}]({system.lower()}-results/DASHBOARD.md)"
        lines.append(f'| {row["device"]} | {mode} | {count} of {len(SCENES[system])} | {row["status"]} |')
    return "\n".join(lines)


def report(directory):
    scenes = {system: diagnostics(directory, system) for system in SCENES}
    return {
        "version": 1,
        "inventory": {
            "chromatic_cli_on_path": shutil.which("chromatic-cli") is not None,
            "usb": inventory(["/usr/sbin/ioreg", "-p", "IOUSB", "-a", "-l", "-w", "0"], usb_candidate),
            "camera": inventory(["/usr/sbin/system_profiler", "SPCameraDataType", "-json"], camera_candidate),
        },
        "regular_diagnostics": scenes,
        "devices": list(device_rows(scenes, reviewed_observations())),
    }


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("Usage: python3 -B tools/pocket/hardware.py DIAGNOSTIC_DIRECTORY | --table")
    try:
        if sys.argv[1] == "--table":
            print(device_table(json.loads((RECORDS / "hardware.json").read_bytes())["devices"]))
        else:
            print(json.dumps(report(Path(sys.argv[1])), indent=2))
    except (OSError, ValueError, KeyError, TypeError) as error:
        sys.exit(f"Could not prepare hardware comparison: {error}")
