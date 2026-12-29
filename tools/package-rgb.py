"""Assemble a native, relocatable RGB installation from reviewed sources."""
# SPDX-License-Identifier: MIT
import gzip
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
                 "watch_game.py", "map_editor.py", "editor.html", "editor.js", "chromatic/cli.py", "chromatic/usb.py", "chromatic/cartridge.py",
                 "chromatic/inputs.py", "chromatic/picker.py", "target-env.sh", "rom-tool",
                 "check-target-toolchain.sh", "build-sm83-toolchain.sh", "rgb-emulator", "rgb-pocket",
                 "frame_png.py", "rgb_screen.py", "game_inspection.py", "generate-inspection.py",
                 "emulator-requirements.txt", "rom/Cargo.toml", "rom/Cargo.lock", "rom/src/lib.rs",
                 "rom/src/metasprite.rs", "rom/src/assets.rs", "rom/src/studio.rs", "rom/src/objects.rs", "rom/src/audio.rs", "rom/src/project.rs", "rom/src/identity.rs", "rom/src/bin/inspect.rs"):
        yield "tools/" + name
    for name in ("workbench.py", "studio/Cargo.toml", "studio/Cargo.lock", "studio/src/main.rs", "studio/src/lib.rs", "studio/src/author.rs", "studio/src/audio.rs", "studio/src/library.rs",
                 "studio/world.html", "studio/world.js", "studio/theme.css", "studio/play.html",
                 "studio/play.js"):
        yield "tools/" + name
    if not mac:
        yield "crates/rgb-emulator/Cargo.toml"
        for path in ROOT.glob("crates/rgb-emulator/src/**/*.rs"):
            yield str(path.relative_to(ROOT))
    for name in ("rgb-hal", "rgb-target", "rgb-inspect", "rgb-game"):
        yield f"crates/{name}/Cargo.toml"
        yield f"crates/{name}/src/lib.rs"
    yield "crates/rgb-game/src/audio.rs"
    yield "crates/rgb-game/src/camera.rs"
    yield "crates/rgb-game/src/metasprite.rs"
    yield "crates/rgb-game/src/rules.rs"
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
    for name in ("README.md", "AGENTS.md", "src/game.rs", "src/lib.rs", "src/inspect_fields.rs",
                 "assets/tiles.png", "assets/metasprite.json", "assets/sprites.png", "assets/world.json", "tests/smoke.json"):
        yield f"{game}/templates/camera/{name}"
    for room in ("grove", "pond", "meadow", "orchard"):
        yield f"{game}/templates/camera/assets/rooms/{room}.json"
    for name in ("Cargo.lock", "README.md", "AGENTS.md", "src/game.rs", "src/lib.rs", "src/inspect_fields.rs",
                 "assets/world.json", "assets/tiles.png", "assets/sprites.png", "assets/rooms/hall.json",
                 "assets/rooms/crypt.json", "assets/rooms/vault.json", "tests/smoke.json", "tests/patrol.json", "tests/ambush.json"):
        yield f"examples/pressure-plate-rom/templates/dungeon/{name}"
    for name in ("hall", "locked", "walk", "crypt", "pickup", "return", "vault", "win"):
        yield f"examples/pressure-plate-rom/templates/dungeon/tests/golden/{name}.png"
    for name in ("README.md","AGENTS.md","src/game.rs","src/lib.rs","src/inspect_fields.rs","assets/studio.json",
                 "tests/smoke.json","tests/route.json","tests/golden/dock.png","tests/golden/lit.png",
                 "tests/golden/keeper.png","tests/golden/Sounding.png"):
        yield f"{game}/templates/relay/{name}"
    for template, asset in (("guards", "guards.txt"), ("layers", "collision.txt")):
        for name in ("README.md", "AGENTS.md", "src/game.rs", "src/inspect_fields.rs", "assets/studio.json",
                     "tests/smoke.json", "assets/" + asset):
            yield f"{game}/templates/{template}/{name}"
    for name in ("README.md", "settings.json", "assets/studio.json", "assets/audio.json", "src/soundtrack.rs", "src/lib.rs", "src/interaction.rs", "src/inspect_fields.rs", "tests/smoke.json", "src/game.rs"):
        yield f"{game}/templates/objects/{name}"
    yield f"{game}/templates/relay/src/interaction.rs"
    yield f"{game}/templates/relay-rules/src/interaction.rs"
    yield f"{game}/templates/relay-rules/src/rules.rs"
    yield f"{game}/templates/relay-rules/lens.patch"
    yield f"{game}/templates/relay-rules/rules.md"
    for name in ("Cargo.toml", "Cargo.lock", "quest.rs", "dock.patch"):
        yield f"{game}/templates/relay-rules/host/{name}"
    if mac:
        # The session build script binds the app and observer to a common source digest.
        yield from ("Cargo.toml", "Cargo.lock", "pocket/session/build.rs", "reference/rgb-pocket.json",
                    "compatibility/rgb-pocket/production.json")
        for pattern in ("pocket/Cargo.toml", "pocket/Cargo.lock", "pocket/rust-toolchain.toml", "pocket/*/Cargo.toml",
                        "pocket/*/src/**/*.rs", "pocket/ffi/include/*.h", "crates/rgb-emulator/Cargo.toml",
                        "crates/rgb-emulator/src/**/*.rs", "apps/RGBPocket/build-rust.sh",
                        "apps/StudioKit/Sources/StudioKit/*.swift", "apps/RGBStudio/build-rust.sh",
                        "apps/RGBStudio/RGBStudio/*.swift", "apps/RGBStudio/Tests/*.swift",
                        "apps/RGBStudio/Tests/Fixtures/objects-*.txt",
                        "apps/RGBStudio/RGBStudio.xcodeproj/project.pbxproj",
                        "apps/RGBStudio/RGBStudio.xcodeproj/xcshareddata/xcschemes/*.xcscheme",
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
            shutil.copy(ROOT / ("tools/rgb-legacy" if name == "tools/rgb" else name), dest)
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


def source(out):
    """Only reviewed source inputs and original art. Build both tools locally."""
    out.mkdir(mode=0o700, parents=True, exist_ok=True)
    owned(out)
    names = [*inputs(True), "tools/new-game.rs", "crates/xtask/src/starter.rs",
             "tools/install-rgb.py", "tools/legacy-install.md"]
    with TemporaryDirectory() as tmp:
        root = Path(tmp) / "rgb"
        files = {}
        for name in sorted(names):
            original = ROOT / ("tools/rgb-legacy" if name == "tools/rgb" else name)
            if original.resolve() != original or not original.is_file():
                raise ValueError(f"Expected regular source input {name}")
            data = original.read_bytes()
            if name.endswith((".gb", ".gbc", ".ram", ".sav", ".dylib", ".so", ".a")) or any(
                    prefix in data for prefix in (b"/Users/", b"/var/folders/", b"/home/")):
                raise ValueError(f"Unexpected distribution input {name}")
            if not name.endswith((".png", ".bin")):
                data.decode("utf-8")
                if b"\x00" in data:
                    raise ValueError(f"Unexpected binary {name}")
            name = {"tools/install-rgb.py": "install.py", "tools/legacy-install.md": "README.md"}.get(name, name)
            dest = root / name
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(data)
            dest.chmod(0o755 if original.stat().st_mode & 0o111 else 0o644)
            files[name] = digest(dest)
        (root / "bundle.json").write_text(json.dumps(dict(host="source", files=files), sort_keys=True) + "\n")
        publish(root, out / "rgb-source.tar.gz")


def publish(root, archive):
    # Atomic, no-clobber publication, even if another build races this one.
    owned(archive.parent)
    with TemporaryDirectory(dir=archive.parent) as work:
        pending = Path(work) / archive.name
        with pending.open("xb") as stream, gzip.GzipFile(filename="", fileobj=stream, mode="wb", mtime=0) as zipped, \
                tarfile.open(fileobj=zipped, mode="w") as tar:
            def neutral(info):
                info.uid = info.gid = info.mtime = 0
                info.uname = info.gname = ""
                info.mode = 0o755 if info.isdir() or info.mode & 0o111 else 0o644
                return info
            tar.add(root, "rgb", filter=neutral)
        checksum = digest(pending)
        os.link(pending, archive)
        print(f"{checksum}  {archive.name}")


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--source":
        source(Path(sys.argv[2]).absolute())
    elif len(sys.argv) == 2 and not sys.argv[1].startswith("-"):
        build(Path(sys.argv[1]).absolute())
    else:
        sys.exit("usage: package-rgb.py [--source] DIRECTORY")
