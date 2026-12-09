"""Validate every exported production checkpoint against the RP00 contract."""
from hashlib import sha256
import json
from pathlib import Path
import sys

from jsonschema import Draft202012Validator

validator = Draft202012Validator(json.loads(Path("compatibility/rgb-pocket/contracts.schema.json").read_text()))
for role in ("lantern-room", "pressure-plate", "paging", "handoff", "color", "selected"):
    directory = Path(sys.argv[1]) / role
    replay = json.loads((directory / "replay.json").read_text())
    validator.validate(replay)
    expected = 12 if role in ("lantern-room", "pressure-plate") else 2
    if len(replay["checkpoints"]) != expected:
        raise ValueError(f"{role} expected {expected} checkpoints")
    for point in replay["checkpoints"]:
        name = f'frame-{point["frame"]}.json'
        if point["observation"] != name:
            raise ValueError("unexpected observation path")
        data = json.loads((directory / name).read_text())
        validator.validate(data)
        if any(point[key] != data[key] for key in ("frame", "cycle")):
            raise ValueError(f"{name} has the wrong frame or cycle")
print("Validated 6 replays and 32 observations against the Pocket file contracts.")


# Independently reconstruct the build identity using package-relative names.
# Detect omissions such as nested source files or a changed toolchain pin.

base = Path("pocket/session")
files = ["build.rs", "Cargo.toml", "../Cargo.toml", "../Cargo.lock",
         "../rust-toolchain.toml", "../../Cargo.toml", "../../Cargo.lock",
         "../../crates/rgb-emulator/Cargo.toml", "../../reference/rgb-pocket.json"]
for folder in ("src", "../../crates/rgb-emulator/src"):
    files.extend(str(path.relative_to(base)) for path in (base / folder).rglob("*") if path.is_file())
revision = sha256()
for name in sorted(files, key=lambda name: Path(name).parts):
    data = (base / name).read_bytes()
    revision.update(name.encode())
    revision.update(len(data).to_bytes(8, "little"))
    revision.update(data)
if revision.hexdigest() != replay["engine_revision"]:
    raise ValueError("replay revision does not identify the current build inputs")
