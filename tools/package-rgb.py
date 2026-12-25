"""Assemble a native, relocatable RGB installation from reviewed sources."""
# SPDX-License-Identifier: MIT
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory

from managed_tools import digest, owned

ROOT = Path(__file__).resolve().parents[1]


def inputs(mac):
    yield from ("LICENSE", "LICENSES/Rust-GB-MIT.txt", "LICENSES/Rust-MIT.txt",
                "LICENSES/SM83-builtins.txt", "LICENSES/chromatic-cli-MIT.txt", "THIRD_PARTY_NOTICES.md",
                "reference/rust-target.json", "reference/prebuilt.json")
    for name in ("rgb", "managed_tools.py", "development.py", "prebuilt.py", "game_test.py",
                 "watch_game.py", "chromatic/cli.py", "chromatic/usb.py", "chromatic/cartridge.py",
                 "chromatic/inputs.py", "chromatic/picker.py", "target-env.sh", "rom-tool",
                 "check-target-toolchain.sh", "build-sm83-toolchain.sh", "rgb-emulator", "rgb-pocket",
                 "frame_png.py", "rgb_screen.py", "game_inspection.py", "generate-inspection.py",
                 "emulator-requirements.txt", "rom/Cargo.toml", "rom/Cargo.lock", "rom/src/lib.rs",
                 "rom/src/assets.rs", "rom/src/project.rs", "rom/src/identity.rs", "rom/src/bin/inspect.rs"):
        yield "tools/" + name
    for name in ("rgb-hal", "rgb-target", "rgb-inspect", "rgb-game"):
        yield f"crates/{name}/Cargo.toml"
        yield f"crates/{name}/src/lib.rs"
    game = "examples/pressure-plate-rom"
    for name in ("Cargo.toml", "Cargo.lock", "header.toml", "assets/tiles.bin", "assets/cells.bin",
                 "starter-play.sh", "starter-agents.md", "starter-guide.md", "inspect-objects.json",
                 "src/art.rs", "src/game.rs", "src/inspect_fields.rs", "src/inspection.rs", "src/lib.rs",
                 "templates/authoring.md", "templates/tiles.png", "templates/player.png", "templates/lib.rs",
                 "templates/inspect_fields.rs", "templates/blank.rs", "templates/platformer.rs"):
        yield f"{game}/{name}"
    for template in ("blank", "top-down", "platformer"):
        for suffix in (".json", ".test.json"):
            yield f"{game}/templates/{template}{suffix}"
    for name in ("Cargo.lock", "README.md", "AGENTS.md", "src/game.rs", "src/lib.rs", "src/inspect_fields.rs",
                 "assets/world.json", "assets/tiles.png", "assets/sprites.png", "assets/rooms/hall.json",
                 "assets/rooms/crypt.json", "assets/rooms/vault.json", "tests/smoke.json", "tests/patrol.json", "tests/ambush.json"):
        yield f"examples/pressure-plate-rom/templates/dungeon/{name}"
    for name in ("hall", "locked", "walk", "crypt", "pickup", "return", "vault", "win"):
        yield f"examples/pressure-plate-rom/templates/dungeon/tests/golden/{name}.png"
    if mac:
        # The session build script binds the app and observer to a common source digest.
        yield from ("Cargo.toml", "Cargo.lock", "pocket/session/build.rs", "reference/rgb-pocket.json",
                    "compatibility/rgb-pocket/production.json")
        for pattern in ("pocket/Cargo.toml", "pocket/Cargo.lock", "pocket/rust-toolchain.toml", "pocket/*/Cargo.toml",
                        "pocket/*/src/**/*.rs", "pocket/ffi/include/*.h", "crates/rgb-emulator/Cargo.toml",
                        "crates/rgb-emulator/src/**/*.rs", "apps/RGBPocket/build-rust.sh",
                        "apps/RGBPocket/RGBPocket/*.swift", "apps/RGBPocket/Tests/*.swift",
                        "apps/RGBPocket/RGBPocket.xcodeproj/project.pbxproj",
                        "apps/RGBPocket/RGBPocket.xcodeproj/xcshareddata/xcschemes/*.xcscheme"):
            for path in ROOT.glob(pattern):
                yield str(path.relative_to(ROOT))


def build(out):
    host = subprocess.check_output(["rustc", "-vV"], text=True).split("host: ")[1].splitlines()[0]
    if host not in ("aarch64-apple-darwin", "x86_64-unknown-linux-gnu"):
        raise ValueError(f"unsupported host {host}")
    gb = json.loads((ROOT / "reference/rust-target.json").read_bytes())["rust_gb"]
    out.mkdir(mode=0o700, parents=True, exist_ok=True)
    owned(out)
    if os.path.lexists(out / f"rgb-{host}.tar.gz"):
        raise FileExistsError("Choose an output directory without an existing RGB archive")
    with TemporaryDirectory() as tmp:
        root = Path(tmp) / "rgb"
        for name in inputs(host.endswith("darwin")):
            dest = root / name
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(ROOT / name, dest)
        shutil.copy(ROOT / "tools/install-rgb.py", root / "install.py")
        (root / "bin").mkdir()
        subprocess.run(["rustc", "--edition=2021", "-O", "--remap-path-prefix", f"{ROOT}=/rgb",
                        "tools/new-game.rs", "-o", root / "bin/rgb-new"], cwd=ROOT, check=True)
        home = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")).resolve()
        flags = ["--remap-path-prefix", f"{home}=/cargo", "--remap-path-prefix", f"{tmp}=/build"]
        stage = Path(tmp) / "packager"
        subprocess.run(["cargo", "install", "--locked", "--root", stage, "--git", gb["repository"],
                        "--rev", gb["commit"], "cargo-gb"], cwd=ROOT, check=True,
                       env=dict(os.environ, CARGO_ENCODED_RUSTFLAGS="\x1f".join(flags)))
        for name in ("bin/cargo-gb", ".crates2.json"):
            shutil.copy(stage / name, root / name)
        files = {}
        for path in sorted(root.rglob("*")):
            if path.is_file():
                if any(prefix in path.read_bytes() for prefix in (b"/Users/", b"/var/folders/", b"/home/")):
                    raise ValueError(f"possible personal build path in {path.name}")
                files[str(path.relative_to(root))] = digest(path)
        (root / "bundle.json").write_text(json.dumps(dict(host=host, files=files), indent=2) + "\n")
        publish(root, out / f"rgb-{host}.tar.gz")


def publish(root, archive):
    # Atomic, no-clobber publication, even if another build races this one.
    owned(archive.parent)
    with TemporaryDirectory(dir=archive.parent) as work:
        pending = Path(work) / archive.name
        with tarfile.open(pending, "x:gz") as tar:
            def neutral(info):
                info.uid = info.gid = info.mtime = 0
                info.uname = info.gname = ""
                return info
            tar.add(root, "rgb", filter=neutral)
        checksum = digest(pending)
        os.link(pending, archive)
        print(f"{checksum}  {archive.name}")


if __name__ == "__main__":
    build(Path(sys.argv[1]).absolute())
