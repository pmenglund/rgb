"""Build the two named fixtures and a relocated, independently extended starter."""
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from inspection_inputs import identities

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))
from game_inspection import package


def build(root, game, role, out):
    named = role != "ordinary"
    if role == "faulty":
        path = game / "src/lib.rs"
        old = "let count = if was_open == room.door_open { 2 } else { 3 };"
        code = path.read_text()
        if code.count(old) != 1:
            raise ValueError("P05 missed-redraw mutation no longer applies")
        path.write_text(code.replace(old, "let count = 2;"))
    env = dict(os.environ, CARGO_TARGET_DIR=str(root / "target"), CARGO_NET_OFFLINE="true")
    if named:
        env["RUSTFLAGS"] = "--cfg rgb_inspect --cfg rgb_inspect_named"
    locked = (root / "Cargo.lock").read_bytes()
    subprocess.run(["cargo", "metadata", "--locked", "--offline", "--format-version", "1"],
                   cwd=game, env=env, check=True, stdout=subprocess.DEVNULL)
    subprocess.run(["cargo", "gb", "build"], cwd=game, env=env, check=True)
    if (root / "Cargo.lock").read_bytes() != locked:
        raise ValueError("inspection build changed the prepared lock")
    rom = game / "target/pressure-plate.gb"
    if not named:
        sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
        llvm = os.environ.get("RGB_LLVM_BIN", Path(sysroot).parent / "llvm/bin")
        listing = subprocess.check_output([Path(llvm) / "llvm-nm", "--defined-only", "--print-size",
                                           rom.with_suffix(".elf")], text=True)
        if "RGB_INSPECT" in listing or "rgb-inspect" in locked.decode():
            raise ValueError("inspection storage or dependency in production")
        if rom.read_bytes() != (out.parent / "pressure-plate.gb").read_bytes():
            raise ValueError("ordinary build differs from production")
        return dict(role=role, rom_sha256=sha256(rom.read_bytes()).hexdigest(), inspection_symbol=False)
    os.chdir(game)
    try:
        packaged = package(rom, named=True)
    finally:
        os.chdir(ROOT)
    descriptor = packaged.with_suffix(".inspect.json")
    shutil.copyfile(packaged, out / f"{role}.gb")
    shutil.copyfile(descriptor, out / f"{role}.inspect.json")
    return dict(role=role, rom_sha256=sha256(packaged.read_bytes()).hexdigest(),
                descriptor_sha256=sha256(descriptor.read_bytes()).hexdigest())


def main(out):
    if out.is_symlink() or out.exists() and not out.is_dir():
        raise ValueError("expected a private fixture directory")
    with tempfile.TemporaryDirectory(dir=out.parent) as scratch:
        work = Path(scratch).resolve()
        stage = work / "inspection"
        stage.mkdir(mode=0o700)
        shutil.copyfile(out.parent / "pressure-plate.gb", work / "pressure-plate.gb")
        roles = []
        for role in ("ordinary", "named", "faulty"):
            dest = work / role
            args = ["sh", "tools/prepare-target-workspace.sh", "pressure-plate-rom", dest]
            subprocess.run(args + ([] if role == "ordinary" else ["named"]), check=True)
            roles.append(build(dest, dest / "examples/pressure-plate-rom", role, stage))
        starter = work / "starter"
        subprocess.run(["cargo", "xtask", "new-game", starter], check=True)
        moved = starter.rename(work / "Relocated starter")
        config = moved / "inspect-objects.json"
        data = json.loads(config.read_text())
        data["parameters"].append(dict(name="clock_tick", type="u16"))
        data["objects"].append(dict(name="clock", fields=[dict(name="tick", type="u16le", source="clock_tick")]))
        source = moved / "src/lib.rs"
        source.write_text(source.read_text().replace("inspection::publish(update, old, was_open);",
                                                    "inspection::publish(update, old, was_open, update);"))
        config.write_text(json.dumps(data))
        subprocess.run([sys.executable, "-B", moved / "tools/generate-inspection.py", moved, moved], check=True)
        roles.append(build(moved, moved, "extended", stage))
        roles[0]["build_inputs"] = identities()
        (stage / "manifest.json").write_text(json.dumps(roles, indent=2) + "\n")
        if out.exists():
            if sorted(p.name for p in out.iterdir()) != sorted(p.name for p in stage.iterdir()):
                raise ValueError("incomplete fixture directory, choose a fresh RGB_POCKET_FIXTURES")
            for p in stage.iterdir():
                existing = out / p.name
                if existing.is_symlink() or not existing.is_file() or existing.stat().st_size != p.stat().st_size or existing.read_bytes() != p.read_bytes():
                    raise ValueError(f"refusing to replace {p.name}, choose a fresh RGB_POCKET_FIXTURES")
        else:
            stage.replace(out)


if __name__ == "__main__":
    main(Path(sys.argv[1]).absolute() / "inspection")
