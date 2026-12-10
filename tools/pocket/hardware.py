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


RECORDS = Path(__file__).resolve().parents[2] / "compatibility/rgb-pocket"
SCENES = {"DMG": ("sprites", "window", "interrupts", "banks"),
          "CGB": ("palette", "graphics")}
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
        "devices": [dict(device=device, system=system, status="pending", observation=None)
                    for system in SCENES for device in ("Chromatic", "Nintendo")],
    }


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("Usage: python3 -B tools/pocket/hardware.py DIAGNOSTIC_DIRECTORY")
    try:
        print(json.dumps(report(Path(sys.argv[1])), indent=2))
    except (OSError, ValueError, KeyError, TypeError) as error:
        sys.exit(f"Could not prepare hardware comparison: {error}")
