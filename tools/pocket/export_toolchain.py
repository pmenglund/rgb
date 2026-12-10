"""Publish only a verified Linux compiler and the two ROM layout tools."""
from hashlib import file_digest
import json
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory


BUILD = Path("build/x86_64-unknown-linux-gnu")
SOURCE_LINKS = {Path("stage1/lib/rustlib") / name / "rust" for name in ("src", "rustc-src")}


def digest(path):
    if path.is_symlink() or not path.is_file():
        raise ValueError(f"unexpected compiler entry: {path}")
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def verify(root, expected):
    directories = {parent for name in expected for parent in name.parents}
    for path in root.rglob("*"):
        name = path.relative_to(root)
        if path.is_symlink() or name not in (directories if path.is_dir() else expected):
            raise ValueError(f"unexpected export: {name}")
    for name, checksum in expected.items():
        if digest(root / name) != checksum:
            raise ValueError(f"compiler copy differs: {name}")


def export(source, dest):
    build = source / BUILD
    names = [Path("llvm/bin") / tool for tool in ("llvm-nm", "llvm-size")]
    for path in (build / "stage1").rglob("*"):
        name = path.relative_to(build)
        if path.is_symlink() and name in SOURCE_LINKS:
            continue
        if path.is_symlink() or not path.is_dir():
            names.append(name)
    expected = {BUILD / name: digest(build / name) for name in names}
    if dest.exists() or dest.is_symlink():
        raise FileExistsError(dest)
    with TemporaryDirectory(dir=dest.parent) as tmp:
        staging = Path(tmp) / "rust-z80"
        for name in expected:
            (staging / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(source / name, staging / name, follow_symlinks=False)
        verify(staging, expected)
        stage1 = staging / BUILD / "stage1"
        checksums = json.loads((stage1 / "rgb-toolchain.json").read_bytes())["checksums"]
        subprocess.run(["sha256sum", "--strict", "-c", "-"], cwd=stage1,
                       input=checksums, text=True, check=True)
        staging.rename(dest)
    print(f"Verified {len(expected)} exported files including llvm-nm and llvm-size.")


if __name__ == "__main__":
    export(Path(sys.argv[1]), Path(sys.argv[2]))
