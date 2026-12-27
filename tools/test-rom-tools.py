"""Compare Rust cartridge outputs to Python references on identical linker inputs."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory


ROOT = Path.cwd()
ROM = ROOT / "tools/rom-tool"
LLVM = Path(os.environ.get("RGB_LLVM_BIN") or Path(subprocess.check_output(
    ["rustc", "--print", "sysroot"], text=True).strip()).parent / "llvm/bin")


def run(*args, cwd=ROOT, **env):
    subprocess.run(args, cwd=cwd, env=dict(os.environ, CARGO_NET_OFFLINE="true", **env), check=True)


def compare(left, right, *files):
    for name in files:
        if (left / name).read_bytes() != (right / name).read_bytes():
            raise ValueError(f"{name} differs between {left} and {right}")
    print("Identical:", ", ".join(files))


def reject(reason, *args, **env):
    result = subprocess.run(args, env=dict(os.environ, **env), capture_output=True, text=True)
    if not result.returncode or reason not in result.stderr:
        raise ValueError(f"expected rejection for {reason}: {result.stderr}")


def inspection(tmp):
    work = tmp / "named"
    run("sh", "tools/prepare-target-workspace.sh", "pressure-plate-rom", work, "named")
    game = work / "examples/pressure-plate-rom"
    run("cargo", "gb", "build", cwd=game, CARGO_TARGET_DIR=str(work / "target"),
        RUSTFLAGS="--cfg rgb_inspect --cfg rgb_inspect_named")
    rom = game / "target/pressure-plate.gb"
    descriptor = rom.parent / "inspection/pressure-plate.inspect.json"
    run("sh", ROM, "inspect", "--named", rom, cwd=game)
    actual = descriptor.read_bytes()
    run(sys.executable, "-B", "-c", "from pathlib import Path; import sys; "
        "sys.path.insert(0,sys.argv[1]); from game_inspection import package; "
        "package(Path(sys.argv[2]),named=True)", ROOT / "tools", rom, cwd=game)
    if actual != descriptor.read_bytes():
        raise ValueError("named inspection descriptor differs")
    print("Identical: named inspection descriptor")


def room(tmp):
    old, new = tmp / "reference", tmp / "rust"
    run(sys.executable, "-B", "tools/room-assets.py", old)
    run("sh", ROM, "room", "demo/room.json", new)
    compare(old, new, "tiles.bin", "cells.bin", "script.bin", "positions.rs")
    spec = json.loads(Path("demo/room.json").read_text())
    spec["player"] = spec["lantern"]
    bad = tmp / "bad.json"
    bad.write_text(json.dumps(spec))
    reject("distinct cells", "sh", ROM, "room", bad, new)
    work = tmp / "demo"
    run("sh", "tools/prepare-target-workspace.sh", "demo-rom", work)
    run("sh", "tools/build-demo.sh", new, work, RGB_REPLAY_STATE="1")
    run(sys.executable, "-B", "tools/package-demo.py", work / "examples/demo-rom/target",
        LLVM, old, RGB_REPLAY_STATE="1")
    compare(old, new, "lantern-room.gb", "layout.json", "lantern-room.elf")


def raven(tmp):
    old = tmp / "raven"
    old.mkdir()
    # cargo-gb writes beside the manifest. Keep the candidate checkout read-only.
    game = tmp / "examples/lost-raven-rom"
    shutil.copytree(ROOT / "examples/lost-raven-rom", game,
                    ignore=shutil.ignore_patterns("target", "__pycache__"))
    new = tmp / "raven-rust"
    new.mkdir()
    run("rustc", "--edition=2021", "export.rs", "-o", new / "export", cwd=game)
    run("cargo", "gb", "build", cwd=game)
    run("sh", ROM, "raven", new, LLVM, cwd=game)
    shutil.copy2(new / "export", old / "export")
    run(sys.executable, "-B", "pack.py", old, LLVM, cwd=game)
    compare(old, new, "lost-raven.gbc", "layout.json")


def arcade(tmp):
    old, new = tmp / "old arcade", tmp / "new arcade"
    tool = subprocess.check_output(["sh", ROM, "--path"], text=True).strip()
    for inspected in (True, False):
        work = tmp / f"arcade-{inspected}"
        games = "pressure-plate,lantern-room"
        if inspected:
            games = "lost-raven," + games
        env = dict(RGB_MULTICART_GAMES=games, RGB_MULTICART_INSPECT=str(int(inspected)),
                   RGB_MULTICART_SAVE=str(int(inspected)), RGB_MULTICART_LAUNCH_OUT="",
                   RGB_ARCADE_TEST_MISSED_DOOR="0", RGB_ROM_TOOL=tool, CARGO_TARGET_DIR=str(work / "target"),
                   RUSTFLAGS="--cfg arcade_inspect --cfg arcade_save" if inspected else "")
        run(tool, "prepare", work, **env)
        ref = tmp / f"oracle-{inspected}"
        python = [sys.executable, "-B", ROOT / "tools/package-multicart.py"]
        run(*python, "prepare", ref, **env)
        cart = Path("examples/multicart-rom")
        compare(work / cart, ref / cart, "colors.bin", "map.bin", "attrs.bin", "tiles.bin", "Cargo.toml")
        run("cargo", "gb", "build", cwd=work / cart, **env)
        compare(ROOT / cart, work, "Cargo.lock")
        if inspected:
            shutil.copy2(tmp / "raven-rust/export", work / "export")
        run(tool, "pack", work, LLVM, new, **env)
        run(*python, "pack", work, LLVM, old, **env)
        if not inspected:
            # Prove a bad entry point cannot replace a previously published game.
            flat = work / cart / "target/rgb-multicart.gbc"
            data = bytearray(flat.read_bytes())
            offset = json.loads((new / "manifest.json").read_text())["symbols"]["_GAMES"][0]
            data[offset + 4] ^= 1
            flat.write_bytes(data)
            reject("incorrect menu dispatch", tool, "pack", work, LLVM, new, **env)
        compare(old, new, "rgb-multicart.gbc", "manifest.json", "rgb-multicart.elf")
        if inspected:
            compare(old, new, "rgb-multicart.inspect.json")
        elif (new / "rgb-multicart.inspect.json").exists():
            raise ValueError("stale descriptor after switching to a plain build")


if __name__ == "__main__":
    with TemporaryDirectory(prefix="RGB parity ") as directory:
        for check in (room, inspection, raven, arcade):
            check(Path(directory))
