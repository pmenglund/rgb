"""Build private Swift inspector examples with the exact staged inputs. Run from repo root."""
# SPDX-License-Identifier: MIT
from hashlib import sha256
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools/pocket"))
spec = importlib.util.spec_from_file_location("inspection", ROOT / "tools/pocket/build-inspection.py")
builder = importlib.util.module_from_spec(spec)
spec.loader.exec_module(builder)


def dump(path, value):
    path.write_text(json.dumps(value, sort_keys=True, indent=2) + "\n")
    return sha256(path.read_bytes()).hexdigest()


def retain(dest, stage, role):
    work = stage / "workspace"
    subprocess.run(["sh", "tools/prepare-target-workspace.sh", "pressure-plate-rom", work, "named"], check=True)
    game = work / "examples/pressure-plate-rom"
    # The reviewed builder mutates the faulty copy *before* compiling.
    info = builder.build(work, game, role, stage)
    rom, descriptor = info["rom_sha256"], info["descriptor_sha256"]
    saved = stage / "snapshot"
    saved.mkdir()
    for p in work.rglob("*"):
        rel = p.relative_to(work)
        if "target" in rel.parts:
            continue
        if p.is_symlink():
            raise ValueError("linked build input")
        if p.is_file() and p.suffix in {".toml", ".lock", ".rs", ".bin", ".json"}:
            out = saved / rel
            out.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(p, out)
    prefix = "examples/pressure-plate-rom/src/"
    links = [dict(file=prefix+"game.rs", symbol="DOOR", anchor="pub const DOOR:"),
             dict(file=prefix+"game.rs", symbol="Room::ground", anchor="pub fn ground("),
             dict(file=prefix+"lib.rs", symbol="Display write", anchor="let writes = [")]
    targets = [
        dict(id="door", name="Door", room="Pressure Plate", layer="Terrain", order=0,
             x=72, y=64, w=8, h=8, fields=["door.open"], links=links),
        dict(id="player", name="Player", room="Pressure Plate", layer="Actors", order=1,
             x=0, y=0, w=8, h=8, column="player.x", row="player.y", scale=8,
             fields=["player.x", "player.y"], links=[
                 dict(file=prefix+"game.rs", symbol="Room::move_player", anchor="pub fn move_player(")])]
    inputs = {p.relative_to(saved).as_posix(): sha256(p.read_bytes()).hexdigest()
              for p in sorted(saved.rglob("*")) if p.is_file()}
    revision = dump(stage / "inputs.json", inputs)
    manifest = dict(version=1, rom=rom, descriptor=descriptor, revision=revision, targets=targets)
    receipt = dict(version=1, manifest=dump(stage / "selection.json", manifest), rom=rom,
                   descriptor=descriptor, revision=revision, template="pressure-plate",
                   toolchain=sha256(Path("reference/rust-target.json").read_bytes()).hexdigest())
    dump(stage / "receipt.json", receipt)
    (stage / (role + ".gb")).rename(stage / "game.gb")
    (stage / (role + ".inspect.json")).rename(stage / "game.inspect.json")
    shutil.rmtree(work)
    final = dest / rom
    if final.exists():
        if not all((final / p.name).read_bytes() == p.read_bytes()
                   for p in stage.iterdir() if p.is_file()) or any(
                       sha256((final / "snapshot" / f).read_bytes()).hexdigest() != h
                       for f, h in inputs.items()):
            raise ValueError("conflicting retained build")
    else:
        stage.rename(final)
    print(final / "game.gb", flush=True)


def main():
    os.chdir(ROOT)
    os.umask(0o077)
    subprocess.run(["sh", "tools/check-target-toolchain.sh"], check=True)
    dest = Path(sys.argv[1]).absolute()
    dest.mkdir(mode=0o700, parents=True, exist_ok=True)
    if dest.resolve() != dest or dest.stat().st_uid != os.getuid() or dest.stat().st_mode & 0o077:
        raise ValueError("choose a private, unlinked directory")
    for role in ("named", "faulty"):
        with tempfile.TemporaryDirectory(dir=dest) as scratch:
            stage = Path(scratch) / "build"
            stage.mkdir()
            retain(dest, stage, role)


if __name__ == "__main__":
    main()
