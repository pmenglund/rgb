"""Check comparison preparation with disposable ROM copies and synthetic inventories."""
from hashlib import sha256
import json
from pathlib import Path
import plistlib
import runpy
import shutil
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

import hardware
from comparison import require


def rejected(directory, reason):
    try:
        hardware.report(directory)
    except ValueError as error:
        require(reason in str(error), "unexpected rejection")
    else:
        raise AssertionError("invalid diagnostic accepted")


source = Path(sys.argv[1])
usb = {"IORegistryEntryChildren": [{"USB Vendor Name": "ModRetro", "USB Serial Number": "private"}]}
camera = {"SPCameraDataType": [{"_name": "USB Capture", "spcamera_unique-id": "private"}]}
with TemporaryDirectory() as tmp, patch.object(hardware.subprocess, "check_output") as read:
    directory = Path(tmp)
    for scenes in hardware.SCENES.values():
        for name in scenes:
            filename = name + "-regular.gb"
            shutil.copyfile(source / filename, directory / filename)
    for root in (usb, [usb]):
        read.side_effect = [plistlib.dumps(root), json.dumps(camera).encode()]
        result = hardware.report(directory)
        require("private" not in json.dumps(result), "inventory identifier escaped")
        require(result["inventory"]["usb"] == result["inventory"]["camera"] == "candidate",
                "missed possible capture path")
        pairs = {(row["device"], row["system"]) for row in result["devices"]
                 if row["status"] == "pending" and row["observation"] is None}
        require(pairs == {(d, s) for d in ("Chromatic", "Nintendo") for s in ("DMG", "CGB")},
                "a candidate cannot establish device behavior")
    read.side_effect = [OSError(), b"invalid"]
    inventory = hardware.report(directory)["inventory"]
    require(inventory["usb"] == inventory["camera"] == "unavailable", "failed probe reported absence")

    path = directory / "palette-regular.gb"
    path.write_bytes((source / "palette.gb").read_bytes())
    rejected(directory, "wrong regular cartridge")
    path.unlink()
    rejected(directory, "missing or invalid")
    path.symlink_to((source / path.name).resolve())
    rejected(directory, "missing or invalid")
    shutil.copytree(hardware.RECORDS, directory / "records")
    path.unlink()
    shutil.copyfile(source / path.name, path)
    with patch.object(hardware, "RECORDS", directory / "records"):
        (hardware.RECORDS / "dmg-results/banks.json").write_text("{}")
        rejected(directory, "wrong comparison evidence")
print("Verified six diagnostic identities, four pending device results and rejection controls.")

# No USB or camera access. A synthetic capture tests bookkeeping only.
validate = runpy.run_path(str(Path(__file__).with_name("check-observation.py")))["validate"]
sheet = json.loads((hardware.RECORDS / "hardware.json").read_bytes())
for key in ("regular_diagnostics", "devices"):
    require(sheet[key] == result[key], "checked-in hardware sheet is stale")
with TemporaryDirectory() as tmp:
    folder = Path(tmp)
    (folder / "capture.bin").write_bytes(b"synthetic")
    scene = next(r for r in sheet["regular_diagnostics"]["CGB"] if r["id"] == "palette")
    record = dict(device="Chromatic", system="CGB", model="synthetic", revision="test", firmware="test",
                  startup="manual", reset="manual", alignment="first scene", manual_steps="held Right",
                  input_method="physical", case="palette", inputs=scene["inputs"],
                  readback_sha256=scene["rom_sha256"], capture="capture.bin",
                  capture_sha256=sha256(b"synthetic").hexdigest(), states=[0]*7 + [1]*3 + [0]*3, verdict="pass")
    require(validate(record, source, folder) is None, "valid record rejected")
    wrong = [1] * 13
    require(validate(dict(record, states=wrong, verdict="fail"), source, folder) == 2, "missed first difference")
    for key, value in dict(device="emulator", system="DMG", firmware="", revision=None, model="<model>", input_method="?",
                           readback_sha256="0"*64, capture="../capture.bin", capture_sha256="0"*64,
                           states=wrong, inputs=[0]*14, alignment="unknown", verdict="fail").items():
        try:
            validate({**record, key: value}, source, folder)
        except ValueError:
            continue
        raise AssertionError(f"accepted wrong {key}")
print("Verified observation checks and first differing picture with synthetic inputs.")
