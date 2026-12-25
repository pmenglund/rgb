"""Detect changes to managed entry points after a trusted local setup."""
# SPDX-License-Identifier: MIT
import hashlib
import json
import os
from pathlib import Path
import stat
import sys
import tempfile


def owned(path, directory=True):
    info = path.lstat()
    valid = stat.S_ISDIR(info.st_mode) if directory else stat.S_ISREG(info.st_mode)
    if not valid or info.st_uid != os.getuid() or info.st_mode & 0o022:
        raise ValueError(f"Expected a user-owned, non-symlink path without group or other writes: {path}")


def digest(path):
    result = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            result.update(block)
    return result.hexdigest()


def check_pocket(base, *, record=False):
    # Older projects validate every key in sm83.json against a fixed list.
    # Pin the newer player separately so those projects remain usable.
    player = base / "RGBPocket-v2.app/Contents/MacOS/RGBPocket"
    receipt = Path.home() / ".config/rgb/pocket-v2.sha256"
    if os.path.lexists(receipt):
        owned(receipt, directory=False)
        if not player.is_file() or receipt.read_text().strip() != digest(player):
            raise ValueError("Managed RGB Pocket v2 changed or disappeared")
    elif record:
        receipt.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
        owned(receipt.parent)
        with tempfile.NamedTemporaryFile("w", dir=receipt.parent, delete=False) as tmp:
            tmp.write(digest(player) + "\n")
        try:
            os.link(tmp.name, receipt)
        finally:
            os.unlink(tmp.name)
    elif os.path.lexists(base / "RGBPocket-v2.app"):
        raise ValueError(f"Missing RGB Pocket v2 record at {receipt}. Inspect the app before reinstalling")


def check(*, record=False):
    home = Path.home()
    base = home / ".local/share/rgb/sm83"
    receipt = home / ".config/rgb/sm83.json"
    for path in (base.parent, base, *(base / name for name in
                 ("rust-z80", "packager", "emulator", "RGBPocket.app", "RGBPocket-v2.app")), receipt.parent):
        if os.path.lexists(path):
            owned(path)
    check_pocket(base)
    expected = {}
    if os.path.lexists(receipt):
        owned(receipt, directory=False)
        expected = json.loads(receipt.read_text())
        if not isinstance(expected, dict) or not expected:
            raise ValueError(f"Invalid RGB tool record: {receipt}")
    elif not record:
        return  # Existing T01 installations can be adopted by the first setup.

    patterns = (
        "rust-z80/build/*/stage1/bin/rustc", "rust-z80/build/*/stage1/lib/librustc_driver-*",
        "rust-z80/build/*/stage1/rgb-toolchain.json", "rust-z80/build/*/llvm/bin/llvm-nm",
        "rust-z80/build/*/llvm/bin/llvm-size", "rust-z80/build/*/llvm/bin/llvm-objdump",
        "packager/bin/cargo-gb", "packager/.crates2.json", "RGBPocket.app/Contents/MacOS/RGBPocket",
        "emulator/bin/python", "emulator/bin/python3",
        "emulator/lib/python*/site-packages/pyboy/__init__.py",
        "emulator/lib/python*/site-packages/numpy/__init__.py",
        "emulator/lib/python*/site-packages/sdl2/__init__.py",
    )
    actual = {}
    for pattern in patterns:
        for path in base.glob(pattern):
            if path.is_file():
                actual[str(path.relative_to(base))] = digest(path)
    for name, checksum in expected.items():
        if actual.get(name) != checksum:
            raise ValueError(f"Managed tool changed or disappeared: {name}. Check {receipt} before reinstalling")
    if record and actual != expected:
        receipt.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
        with tempfile.NamedTemporaryFile("w", dir=receipt.parent, delete=False) as tmp:
            json.dump(actual, tmp, sort_keys=True, indent=2)
            tmp.write("\n")
        os.replace(tmp.name, receipt)


if __name__ == "__main__":
    try:
        check()
    except (ValueError, OSError) as error:
        sys.exit(f"RGB tool check failed: {error}")
