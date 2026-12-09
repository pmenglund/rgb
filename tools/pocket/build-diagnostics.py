"""Build regular and named versions in clean workspaces with the same target lock."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path.cwd()
sys.path.insert(0, str(ROOT / "tools"))
from game_inspection import package

COLOR = {"palette": "blue", "graphics": "attributes"}
CASES = {**COLOR, "sprites": "winning_tile", "window": "scroll_x", "interrupts": "phase", "banks": "marker"}


def bank_image(path):
    # The program and linker data stay in the first two banks. The diagnostic
    # reads one unmistakable marker from each extra 16 KiB page.
    data = bytearray(path.read_bytes())
    if len(data) != 32768 or data[0x147] != 0x19:
        raise ValueError("expected flat MBC5 image")
    for bank in range(2, 8):
        data.extend(bytes([bank]) * 16384)
    data[0x148] = 2
    data[0x14d] = -(sum(data[0x134:0x14d]) + 25) & 255
    data[0x14e:0x150] = ((sum(data[:0x14e]) + sum(data[0x150:])) & 65535).to_bytes(2, "big")
    path.write_bytes(data)


def build(root, name, field, inspected, dest):
    game = root / "examples/diagnostics"
    shutil.copytree(ROOT / "examples/diagnostics/src", game / "src")
    for crate in ["rgb-hal", "rgb-target"] + (["rgb-inspect"] if inspected else []):
        shutil.copytree(ROOT / "crates" / crate, root / "crates" / crate)
    src = ROOT / "examples/diagnostics"
    manifest = (src / "Cargo.toml").read_text()
    (game / "Cargo.toml").write_text(manifest.split("[workspace]")[0])
    (root / "Cargo.toml").write_text('[workspace]\nresolver = "2"\nmembers = ["examples/diagnostics","crates/*"]\n' +
                                     manifest.split("[workspace]")[1])
    shutil.copyfile(src / "Cargo.lock", root / "Cargo.lock")
    header = (src / "header.toml").read_text()
    if name in COLOR:
        header = header.replace('"None"', '"CgbOnly"').replace('RGB DIAGNOSTIC', 'RGB COLOR')
    (game / "header.toml").write_text(header.replace('"Rom"', '"MBC5"') if name == "banks" else header)
    if inspected:
        declaration = dict(parameters=[dict(name="value", type="u8")],
                           objects=[dict(name=name, fields=[dict(name=field, type="u8", source="value")])])
        (game / "inspect-objects.json").write_text(json.dumps(declaration))
        subprocess.run([sys.executable, "-B", "tools/generate-inspection.py", game, root], check=True)
    flags = f'--cfg diagnostic="{name}"' + (" --cfg rgb_inspect" if inspected else "")
    env = dict(os.environ, RUSTFLAGS=flags, CARGO_NET_OFFLINE="true", CARGO_TARGET_DIR=str(root / "target"))
    before = (root / "Cargo.lock").read_bytes()
    subprocess.run(["cargo", "gb", "build"], env=env, cwd=game, check=True)
    if (root / "Cargo.lock").read_bytes() != before:
        raise ValueError("diagnostic changed lockfile")
    rom = game / ("target/pocket-diagnostics.gbc" if name in COLOR else "target/pocket-diagnostics.gb")
    if name == "banks":
        bank_image(rom)
    if inspected:
        os.chdir(game)
        try:
            rom = package(rom, named=True)
        finally:
            os.chdir(ROOT)
        shutil.copyfile(rom.with_suffix(".inspect.json"), dest / f"{name}.inspect.json")
    shutil.copyfile(rom, dest / (name + (".gb" if inspected else "-regular.gb")))


if __name__ == "__main__":
    subprocess.run(["sh", "tools/check-target-toolchain.sh"], check=True)
    out = Path(sys.argv[1]).absolute()
    out.mkdir(parents=True)
    for case, field in CASES.items():
        for inspected in (False, True):
            with tempfile.TemporaryDirectory() as tmp:
                build(Path(tmp).resolve(), case, field, inspected, out)
