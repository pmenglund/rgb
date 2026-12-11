"""Check comparison preparation with disposable ROM copies and synthetic inventories."""
from contextlib import redirect_stdout
from hashlib import sha256
from io import StringIO
import json
from pathlib import Path
import plistlib
import runpy
import shutil
import subprocess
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


def check_table(markdown, rows):
    actual = "\n".join(line for line in markdown.splitlines() if line.startswith("|"))
    require(actual == hardware.device_table(rows), "stale device overview in HARDWARE.md")


def check_links(root, records):
    """Both indexes and their linked files must agree with the reviewed summaries."""
    for system in hardware.SCENES:
        stem = system.lower()
        folder = root / (stem + "-results")
        dashboard = json.loads((folder / "dashboard.json").read_bytes())
        markdown = (folder / "DASHBOARD.md").read_text().splitlines()
        for row in dashboard["cases"]:
            name = row["id"]
            case = json.loads((folder / (name + ".json")).read_bytes())
            links, labels = {}, []
            for device in hardware.DEVICES:
                field = "chromatic" if device == "Chromatic" else "nintendo_" + stem
                record = records.get((system, device, name))
                status = record["verdict"] if record else "pending"
                require(row[field] == case[field] == status, "stale device verdict")
                if record is None:
                    labels.append("pending")
                    continue
                path = folder / f"{name}-{device.lower()}.json"
                require(not path.is_symlink() and path.is_file() and path.stat().st_size <= 8192,
                        "missing reviewed summary")
                data = path.read_bytes()
                require(hardware.load_record(data) == record, "wrong linked observation")
                links[field] = dict(path=path.name, sha256=sha256(data).hexdigest())
                label = "pass" if status == "pass" else f'fail at {record["first_difference"]}'
                labels.append(f"[{label}]({path.name})")
            require(row.get("hardware_evidence") == case.get("hardware_evidence") == (links or None),
                    "wrong dashboard links or digests")
            lines = [line for line in markdown if line.startswith(f"| [{name}]({name}.json) |")]
            require(len(lines) == 1 and lines[0].endswith(" | " + " | ".join(labels) + " |"),
                    "wrong Markdown hardware links")


source = Path(sys.argv[1])
usb = {"IORegistryEntryChildren": [{"USB Vendor Name": "ModRetro", "USB Serial Number": "private"}]}
camera = {"SPCameraDataType": [{"_name": "USB Capture", "spcamera_unique-id": "private"}]}
with (TemporaryDirectory() as tmp, patch.object(hardware.subprocess, "check_output") as read,
      patch.object(hardware, "reviewed_observations", return_value={})):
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
    shutil.copytree(hardware.RECORDS, directory / "records", symlinks=True, ignore=shutil.ignore_patterns("observations"))
    path.unlink()
    shutil.copyfile(source / path.name, path)
    with patch.object(hardware, "RECORDS", directory / "records"):
        (hardware.RECORDS / "dmg-results/banks.json").write_text("{}")
        rejected(directory, "wrong comparison evidence")
print("Verified six diagnostic identities and synthetic inventory controls.")

# No USB or camera access. A synthetic capture tests bookkeeping only.
validate = runpy.run_path(str(Path(__file__).with_name("check-observation.py")))["validate"]
sheet = json.loads((hardware.RECORDS / "hardware.json").read_bytes())
scenes = result["regular_diagnostics"]
checked_in = hardware.reviewed_observations()
check_links(hardware.RECORDS, checked_in)
require(sheet["regular_diagnostics"] == scenes and
        sheet["devices"] == list(hardware.device_rows(scenes, checked_in)),
        "checked-in hardware sheet is stale")
check_table((hardware.RECORDS / "HARDWARE.md").read_text(), sheet["devices"])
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


def candidate(folder, private, first):
    """Exercise the actual CLI, including its unsuccessful exit on a verified mismatch."""
    path = folder / "private.json"
    data = json.dumps(private).encode()
    path.write_bytes(data)
    cmd = [sys.executable, "-B", str(Path(__file__).with_name("check-observation.py")),
           str(source), str(path), "--summary"]
    proc = subprocess.run(cmd, capture_output=True, text=True, timeout=10)
    require(proc.returncode == (0 if first is None else 1), "wrong observation exit status")
    if first is not None:
        require(f"picture {first}." in proc.stderr, "missing divergence")
    result = json.loads(proc.stdout)
    require(result["record_sha256"] == sha256(data).hexdigest() and result["first_difference"] == first,
            "incorrect private record reference")
    require(not ({"manual_steps", "startup", "alignment", "capture", "reset"} & result.keys()),
            "private notes escaped")
    return result


def reject_summary():
    try:
        hardware.reviewed_observations()
    except ValueError:
        return
    raise AssertionError("invalid hardware observation accepted")


def render(root, records):
    dashboard = runpy.run_path(str(Path(__file__).with_name("compare-public.py")))["dashboard_for"]

    def fake_run(case, result):
        result.update(pocket={"status": "pass"}, pyboy={"status": "pass"})

    root.mkdir()
    with redirect_stdout(StringIO()):
        for system in hardware.SCENES:
            require(dashboard(system, records, root, fake_run) == 0, "hardware verdict changed comparison outcome")
    return {p.relative_to(root): p.read_bytes() for p in root.glob("*-results/*")}


with TemporaryDirectory() as tmp:
    folder = Path(tmp)
    (folder / "capture.bin").write_bytes(b"synthetic")
    states = record["states"].copy()
    states[7] = 0
    fail = candidate(folder, dict(record, states=states, verdict="fail"), 9)
    passed = candidate(folder, dict(record, device="Nintendo", firmware="fixed"), None)
    interrupt = next(row for row in scenes["DMG"] if row["id"] == "interrupts")
    alternating = candidate(folder, dict(record, system="DMG", case="interrupts", states=[0, 1] * 4,
                                         inputs=interrupt["inputs"], readback_sha256=interrupt["rom_sha256"]), None)
    # Isolate synthetic summaries from real device results, including future reviewed files.
    for stem in ("dmg", "cgb"):
        shutil.copyfile(hardware.RECORDS / (stem + ".json"), folder / (stem + ".json"))
    with patch.object(hardware, "RECORDS", folder):
        require(not hardware.reviewed_observations(), "private files were treated as observations")
        summaries = folder / "observations"
        summaries.symlink_to(folder, target_is_directory=True)
        reject_summary()
        summaries.unlink()
        summaries.mkdir()
        path = summaries / "cgb-chromatic-palette.json"
        path.symlink_to(folder / "private.json")
        reject_summary()
        path.unlink()
        for invalid in (record, {**fail, "capture": "private.mov"}, {**fail, "model": "a/b"},
                        {**fail, "firmware": "fixed"}, {**fail, "device": "Nintendo"},
                        {**fail, "system": "DMG"}, {**fail, "case": "graphics"},
                        {**fail, "readback_sha256": "0"*64}, {**fail, "inputs": [0]*14},
                        {**fail, "states": [False]*13}, {**fail, "verdict": "pass"},
                        {**fail, "first_difference": 10}, {**fail, "first_difference": 9.0},
                        {**fail, "record_sha256": ""}, {**fail, "capture_sha256": "private"}):
            path.write_text(json.dumps(invalid))
            reject_summary()
        for text in ('{"verdict":"pass",' + json.dumps(fail)[1:], json.dumps(fail) + " "*8192, "{"):
            path.write_text(text)
            reject_summary()
        path.write_text(json.dumps(fail))
        path.rename(summaries / "cgb-chromatic-cgb-acid2.json")
        reject_summary()
        (summaries / "cgb-chromatic-cgb-acid2.json").rename(path)
        (summaries / "cgb-nintendo-palette.json").write_text(json.dumps(passed))
        (summaries / "dmg-chromatic-interrupts.json").write_text(json.dumps(alternating))
        reviewed = hardware.reviewed_observations()
        rows = list(hardware.device_rows(scenes, reviewed))
        statuses = {(row["system"], row["device"]): row["status"] for row in rows}
        overview = hardware.device_table(rows)
        require("| Chromatic | [CGB](cgb-results/DASHBOARD.md) | 1 of 2 | fail |" in overview and
                "| Nintendo | [CGB](cgb-results/DASHBOARD.md) | 1 of 2 | pending |" in overview,
                "overview lost a partial result")
        try:
            check_table(overview.replace("fail", "pass"), rows)
        except ValueError:
            pass
        else:
            raise AssertionError("stale hardware overview accepted")
        require(statuses.pop(("CGB", "Chromatic")) == "fail" and set(statuses.values()) == {"pending"},
                "partial results were misreported")
        graphics = next(row for row in scenes["CGB"] if row["id"] == "graphics")
        graphics_record = dict(passed, case="graphics", readback_sha256=graphics["rom_sha256"])
        for key, value in (("revision", "other"), ("input_method", "injected"), ("revision", passed["revision"])):
            (summaries / "cgb-nintendo-graphics.json").write_text(json.dumps({**graphics_record, key: value}))
            rows = hardware.device_rows(scenes, hardware.reviewed_observations())
            nintendo = next(r for r in rows if (r["system"], r["device"]) == ("CGB", "Nintendo"))
            require(nintendo["status"] == ("pass" if value == passed["revision"] else "pending"),
                    "mixed or complete device results misreported")
    output = folder / "first"
    require(render(output, reviewed) == render(folder / "repeat", reviewed), "unstable dashboard")
    check_links(output, reviewed)
    path = output / "cgb-results/palette-chromatic.json"
    original = path.read_bytes()
    for altered in (original + b" ", json.dumps(passed).encode()):
        path.write_bytes(altered)
        try:
            check_links(output, reviewed)
        except ValueError:
            continue
        raise AssertionError("changed dashboard evidence accepted")
print("Verified reviewed device links, hashes, independent verdicts and rejection controls with synthetic records.")
