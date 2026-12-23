"""Synthetic records only. No device I/O."""

from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import runpy
from tempfile import TemporaryDirectory

api = runpy.run_path(str(Path(__file__).with_name("check-arcade-hardware.py")))


def test(root, battery):
    games = ["pressure-plate", "lost-raven", "lantern-room"]
    rom = bytearray(524288)
    rom[0x147:0x14a] = bytes([27, 4, 2] if battery else [25, 4, 0])
    (root / "rgb-multicart.gbc").write_bytes(rom)
    manifest = root / "manifest.json"
    record = root / "record.json"
    identity = sha256(rom).hexdigest()
    manifest.write_text(json.dumps(dict(save=battery, games=games, rom_sha256=identity)))
    rows = []
    for i, event in enumerate(api["events"](games, battery)):
        filename = f"capture-{i}"
        data = f"synthetic {event}".encode()
        (root / filename).write_bytes(data)
        rows.append(dict(event=event, time_ms=i, matches=True, file=filename, sha256=sha256(data).hexdigest()))
    valid = dict(version=1, device="Chromatic", model="mock", firmware="test", cartridge="test",
                 capture_method="synthetic", operator_steps="test", games=games,
                 rom_sha256=identity, readback_sha256=identity, observations=rows,
                 missing_frames=0, first_difference=None)

    def run(data):
        record.write_text(json.dumps(data))
        return api["check"](manifest, record)

    def reject(data):
        try:
            run(data)
        except (OSError, ValueError):
            return
        raise AssertionError("invalid evidence passed")

    assert run(valid)["battery"] == ("observations_verified" if battery else "pending")
    for key, value in (("observations", rows[:-1]), ("observations", rows[::-1]),
                       ("readback_sha256", "0" * 64), ("games", games[::-1]), ("missing_frames", 1),
                       ("first_difference", 2), ("firmware", "")):
        reject(dict(valid, **{key: value}))
    for key, value in (("file", "../record"), ("sha256", "bad"), ("matches", False), ("time_ms", -1)):
        changed = deepcopy(valid)
        changed["observations"][0][key] = value
        reject(changed)
    (root / "alias").symlink_to("capture-0")
    rows[0]["file"] = "alias"
    reject(valid)


for battery in (False, True):
    with TemporaryDirectory() as temp:
        test(Path(temp), battery)
print("Verified both synthetic Arcade profiles and rejected missing, reordered or tampered observations.")
