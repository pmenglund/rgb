"""Stage only the two reviewed production images. Never ship this directory."""
import hashlib
import json
import os
from pathlib import Path
import stat
import sys
import tempfile


def read_exact(path, size):
    info = path.lstat()
    if not stat.S_ISREG(info.st_mode) or info.st_size != size:
        raise ValueError(f"expected a regular {size}-byte file at {path}")
    with path.open("rb") as stream:
        data = stream.read(size + 1)
    if len(data) != size:
        raise ValueError(f"{path} changed during the read")
    return data


def prepare(destination, builds=Path("target")):
    manifest = Path("compatibility/rgb-pocket/production.json").read_bytes()
    revision = Path("reference/vm-revision").read_text().strip()
    lantern = json.loads(Path(f"docs/journal/{revision}/roms.json").read_text())
    plate = json.loads(Path("docs/journal/V09/plate.json").read_text())["production"]
    inputs = {
        "lantern-room": (builds / "p01/rust/lantern-room.gb", lantern["game"]),
        "pressure-plate": (builds / "p02/pressure-plate.gb", plate),
    }
    files = {}
    for rom in json.loads(manifest)["roms"]:
        path, oracle = inputs.pop(rom["role"])
        if rom["file"] != path.name or rom["sha256"] != oracle["rom_sha256"]:
            raise ValueError(f"{path.name} disagrees with the production oracle")
        data = read_exact(path, rom["bytes"])
        if hashlib.sha256(data).hexdigest() != rom["sha256"]:
            raise ValueError(f"{path} is not the reviewed production ROM")
        files[path.name] = data
    if inputs:
        raise ValueError(f"missing production roles {sorted(inputs)}")
    files["manifest.json"] = manifest

    destination.parent.mkdir(parents=True, exist_ok=True)
    if destination.exists() or destination.is_symlink():
        if destination.is_symlink() or not destination.is_dir():
            raise ValueError(f"expected a fixture directory at {destination}")
        for name, data in files.items():
            path = destination / name
            if path.is_symlink() or (path.exists() and read_exact(path, len(data)) != data):
                raise ValueError(f"refusing to replace {path}, select a fresh RGB_POCKET_FIXTURES")
        if all((destination / name).exists() for name in files):
            return
        if any(destination.iterdir()):
            raise ValueError(f"incomplete fixture directory {destination}, select a fresh RGB_POCKET_FIXTURES")
    with tempfile.TemporaryDirectory(dir=destination.parent) as scratch:
        staged = Path(scratch) / "fixtures"
        staged.mkdir(mode=0o700)
        for name, data in files.items():
            (staged / name).write_bytes(data)
        staged.replace(destination)


if __name__ == "__main__":
    try:
        prepare(Path(sys.argv[1]), Path(os.environ.get("RGB_POCKET_BUILDS", "target")))
    except (OSError, ValueError, KeyError) as error:
        sys.exit(f"Pocket fixture preparation failed ({error}). Run cargo xtask verify-demo verify-pressure-plate first.")
    print(Path(sys.argv[1]) / "manifest.json")
