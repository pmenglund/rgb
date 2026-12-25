"""Prepare the pinned tools and check the same environment used by a standalone game."""
# SPDX-License-Identifier: MIT
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
import tempfile

import managed_tools
import prebuilt


PREREQUISITES = ("cargo", "rustc", "jq", "shasum", "python3")
HOSTS = ("aarch64-apple-darwin", "x86_64-unknown-linux-gnu")


def output(root, *args, env=None):
    result = subprocess.run(args, cwd=root, env=env, capture_output=True, text=True, timeout=30)
    if result.returncode:
        raise ValueError(result.stderr.strip() or f"{args[0]} exited with status {result.returncode}")
    return result.stdout.strip()


def rust_version(root, name):
    version = output(root, name, "--version")
    match = re.match(r"(?:cargo|rustc) (\d+)\.(\d+)", version)
    if not match or tuple(map(int, match.groups())) < (1, 89):
        raise ValueError(f"Game development requires Rust and Cargo 1.89 or later, found {version}")
    return version


def target_environment(root):
    # Pass values as data, including paths with whitespace. Never evaluate shell output.
    keys = ("PATH", "RGB_EMULATOR_PYTHON", "RGB_POCKET_APP")
    values = output(root,
        "sh", "-eu", "-c", r'''. ./tools/target-env.sh
printf '%s\0' "$PATH" "${RGB_EMULATOR_PYTHON:-}" "${RGB_POCKET_APP:-}"''')
    env = os.environ.copy()
    env.update({k: v for k, v in zip(keys, values.split("\0")) if v})
    return env


def pyboy_version(root, python, pin):
    requirements = (root / "tools/emulator-requirements.txt").read_text()
    packages = dict(line.split()[0].split("==") for line in requirements.splitlines()
                    if line and line[0].isalnum() and "==" in line)
    if packages.get("pyboy") != pin:
        raise ValueError("PyBoy requirement differs from the target lock")
    versions = output(root, python, "-IB", "-c",
                      "import pyboy, numpy, sdl2, sys; from importlib.metadata import version; "
                      "print(*(version(name) for name in sys.argv[1:]))", *packages).split()
    if len(versions) != len(packages):
        raise ValueError("could not read installed emulator versions")
    for (name, expected), found in zip(packages.items(), versions):
        if expected != found:
            raise ValueError(f"found {name} {found}, expected {expected}")
    return f"{pin} and pinned dependencies via {python}"


def diagnose(root, lock, require_pyboy):
    checks = {}

    def check(name, probe, fix, required=True):
        try:
            detail = probe()
            ok = True
        except (OSError, ValueError, subprocess.SubprocessError) as error:
            detail = f"{error}. {fix}"
            ok = False
        checks[name] = dict(ok=ok, required=required, detail=detail)

    for name in PREREQUISITES:
        def installed():
            path = shutil.which(name)
            if not path:
                raise ValueError(f"{name} missing from PATH")
            if name in ("cargo", "rustc"):
                return f"{rust_version(root, path)} at {path}"
            if name == "python3":
                return f"{output(root, path, '--version')} at {path}"
            return path
        check(name, installed, f"Install {name} before running rgb setup")
    env = target_environment(root) if checks["jq"]["ok"] else os.environ.copy()

    def target():
        output(root, "sh", "tools/check-target-toolchain.sh", env=env)
        sysroot = Path(output(root, "rustc", "--print", "sysroot", env=env))
        library = sysroot / "lib/rustlib" / lock["target"] / "lib"
        if not any(library.glob("libcore-*.rlib")):
            raise ValueError(f"missing SM83 core library in {library}")
        rustc = shutil.which("rustc", path=env["PATH"])
        packager = shutil.which("cargo-gb", path=env["PATH"])
        return f"{lock['rust']['commit'][:12]} at {rustc}, cargo-gb at {packager}"

    def llvm():
        sysroot = Path(output(root, "rustc", "--print", "sysroot", env=env))
        directory = Path(env.get("RGB_LLVM_BIN") or sysroot.parent / "llvm/bin")
        for name in ("llvm-nm", "llvm-size"):
            if not os.access(directory / name, os.X_OK):
                raise ValueError(f"missing {directory / name}")
        return str(directory)

    def cache():
        output(root, "cargo", "metadata", "--locked", "--offline", "--format-version=1",
               "--manifest-path", "examples/pressure-plate-rom/Cargo.toml", env=env)
        output(root, "cargo", "metadata", "--locked", "--offline", "--format-version=1",
               "--manifest-path", "tools/rom/Cargo.toml", env=env)
        return "Starter and Rust ROM tools available offline"

    check("SM83", target, "Run rgb setup or check the installation against reference/rust-target.json")
    check("LLVM", llvm, "Check RGB_LLVM_BIN or run rgb setup")
    check("Cargo cache", cache, "Run rgb setup with network access")
    if sys.platform == "darwin":
        def pocket():
            app = env.get("RGB_POCKET_APP")
            if not os.environ.get("RGB_POCKET_APP") and app == str(Path.home() / ".local/share/rgb/sm83/RGBPocket.app"):
                raise ValueError("Run rgb setup to add support for dungeon saves")
            if not app or not Path(app).is_absolute() or not os.access(Path(app) / "Contents/MacOS/RGBPocket", os.X_OK):
                raise ValueError(f"RGBPocket.app unavailable at {app or 'the standard locations'}")
            return app
        check("RGB Pocket", pocket, "Run rgb setup or set RGB_POCKET_APP to the full app path")
    python = env.get("RGB_EMULATOR_PYTHON") or shutil.which("python3") or "python3"
    check("PyBoy", lambda: pyboy_version(root, python, lock["emulator"]["version"]),
          "Run rgb setup --pyboy or check RGB_EMULATOR_PYTHON", require_pyboy)
    return checks


def setup(root, lock, require_pyboy, offline, from_source=False):
    managed_tools.check()
    home = Path.home() / ".local/share/rgb/sm83"
    for tool in PREREQUISITES:
        if not shutil.which(tool):
            raise ValueError(f"Install {tool} before running rgb setup")
    for tool in ("rustc", "cargo"):
        rust_version(root, tool)
    compiler = output(root, "rustc", "-vV")
    host = next((s[6:] for s in compiler.splitlines() if s.startswith("host: ")), "")
    if host not in HOSTS:
        raise ValueError(f"Unsupported SM83 build host: {host}")
    home.mkdir(mode=0o700, parents=True, exist_ok=True)

    def command(*args):
        print("Running", *args, flush=True)
        subprocess.run(args, cwd=root, check=True)

    def fresh(path, *, cached=False):
        if os.path.lexists(path):
            raise ValueError(f"Incomplete installation at {path}. Inspect it and move it aside before retrying")
        if offline and not cached:
            raise ValueError(f"Missing {path}. Rerun rgb setup without --offline")

    rust = lock["rust"]
    src = home / "rust-z80"
    missing = not (src / "build" / host / "stage1/bin/rustc").is_file()
    if missing:
        fresh(src, cached=not from_source)
    if missing and not from_source:
        prebuilt.install(root, home, host, lock, offline)
    elif missing:
        for tool in ("git", "cmake", "ninja", "cc", "c++"):
            if not shutil.which(tool):
                raise ValueError(f"Building Rust-Z80 requires {tool}. See docs/journal/T01/BUILD.md")
        print("Building the pinned SM83 compiler from source. This may take several minutes.", flush=True)
        # Publish only completed installations. A failed fetch/build can be retried.
        with tempfile.TemporaryDirectory(dir=home) as work:
            checkout = Path(work) / "rust-z80"
            command("git", "init", "-q", checkout)
            command("git", "-C", checkout, "fetch", "--depth=1", rust["repository"], rust["commit"])
            command("git", "-C", checkout, "checkout", "--detach", rust["commit"])
            command("git", "-C", checkout, "submodule", "update", "--init", "--depth=1",
                    "src/llvm-project", "src/tools/cargo", "library/backtrace")
            command("sh", "tools/build-sm83-toolchain.sh", checkout)
            checkout.rename(src)

    bundle = root / "bundle.json"
    packager = home / "packager"
    if not (packager / "bin/cargo-gb").is_file():
        info = json.loads(bundle.read_bytes()) if bundle.is_file() else None
        fresh(packager, cached=info is not None)
        gb = lock["rust_gb"]
        with tempfile.TemporaryDirectory(dir=home) as work:
            staged = Path(work) / "packager"
            if info is not None and info["host"] != "source":
                if info["host"] != host:
                    raise ValueError("Choose the RGB archive for this host")
                (staged / "bin").mkdir(parents=True)
                for filename in ("bin/cargo-gb", ".crates2.json"):
                    shutil.copy(root / filename, staged / filename)
                    if managed_tools.digest(staged / filename) != info["files"][filename]:
                        raise ValueError(f"Bundled packager checksum mismatch for {filename}")
            else:
                command("cargo", "install", "--locked", *(["--offline"] if offline else []), "--root", staged, "--git", gb["repository"],
                        "--rev", gb["commit"], "cargo-gb")
            staged.rename(packager)
    env = target_environment(root)
    output(root, "sh", "tools/check-target-toolchain.sh", env=env)
    # Arcade constructs a temporary workspace from these same locked inputs.
    fetch = ["cargo", "fetch", "--locked"] + (["--offline"] if offline else [])
    command(*fetch, "--manifest-path", "tools/rom/Cargo.toml")
    games = ["pressure-plate-rom"]
    if not bundle.is_file():
        games.extend(("demo-rom", "lost-raven-rom", "boot-rom"))
    for game in games:
        command(*fetch, "--manifest-path", f"examples/{game}/Cargo.toml")

    venv = home / "emulator"
    pending = venv / ".rgb-installing"
    if require_pyboy and not os.environ.get("RGB_EMULATOR_PYTHON") and (
            not env.get("RGB_EMULATOR_PYTHON") or pending.is_file()):
        if not pending.is_file():
            fresh(venv)
        elif offline:
            raise ValueError("Incomplete PyBoy installation. Rerun setup without --offline")
        if not shutil.which("python3.13"):
            raise ValueError("Install Python 3.13 for the pinned PyBoy wheels")
        # Virtual environments embed absolute paths, so retry in place only
        # for an unfinished environment created by this command.
        if not pending.is_file():
            venv.mkdir()
            pending.touch()
        command("python3.13", "-m", "venv", venv)
        command(venv / "bin/python", "-m", "pip", "install", "--require-hashes",
                "--only-binary=:all:", "-r", "tools/emulator-requirements.txt")
        pyboy_version(root, venv / "bin/python", lock["emulator"]["version"])
        pending.unlink()

    legacy = home / "RGBPocket.app"
    upgrade = not os.environ.get("RGB_POCKET_APP") and env.get("RGB_POCKET_APP") == str(legacy)
    if sys.platform == "darwin" and (upgrade or not env.get("RGB_POCKET_APP")):
        app = home / "RGBPocket-v2.app"
        if os.path.lexists(app):
            raise ValueError(f"Check the existing app at {app} before retrying")
        if not shutil.which("xcodebuild"):
            raise ValueError("Install Xcode to build RGB Pocket or set RGB_POCKET_APP")
        command(*fetch, "--manifest-path", "pocket/Cargo.toml")
        derived = root / "target/rgb-pocket/DerivedData"
        command("xcodebuild", "-quiet", "-project", "apps/RGBPocket/RGBPocket.xcodeproj",
                "-scheme", "RGBPocket", "-configuration", "Release", "-destination",
                f"platform=macOS,arch={platform.machine()}", "-derivedDataPath", derived,
                "CODE_SIGNING_ALLOWED=NO", "build")
        with tempfile.TemporaryDirectory(dir=home) as work:
            staged = Path(work) / app.name
            shutil.copytree(derived / "Build/Products/Release/RGBPocket.app", staged)
            staged.rename(app)
            managed_tools.check_pocket(home, record=True)


def run(root, args):
    require_pyboy = args.pyboy or sys.platform != "darwin"
    try:
        lock = json.loads((root / "reference/rust-target.json").read_text())
        if args.action == "setup":
            old_mask = os.umask(0o077)
            try:
                setup(root, lock, require_pyboy, args.offline, args.from_source)
            finally:
                os.umask(old_mask)
        checks = diagnose(root, lock, require_pyboy)
        if args.action == "setup" and all(c["ok"] or not c["required"] for c in checks.values()):
            managed_tools.check(record=True)
    except (OSError, ValueError, KeyError, subprocess.SubprocessError) as error:
        if getattr(args, "json", False):
            print(json.dumps(dict(ready=False, checks={}, error=str(error))))
        else:
            print(f"RGB {args.action} failed: {error}", file=sys.stderr)
        return 1
    ready = all(c["ok"] or not c["required"] for c in checks.values())
    if getattr(args, "json", False):
        print(json.dumps(dict(ready=ready, checks=checks), indent=2))
    else:
        for name, check in checks.items():
            label = "OK" if check["ok"] else "MISSING" if check["required"] else "OPTIONAL"
            print(f"{label:8} {name:12} {check['detail']}")
        print("Ready to build and play." if ready else "Development setup incomplete.")
    return 0 if ready else 1
