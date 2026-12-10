"""Pack two matching cold exports for private CI. Never upload from this script."""
import gzip
import io
import json
from pathlib import Path
import subprocess
import sys
import tarfile

from compiler_cache import PLATFORM, key
from export_toolchain import BUILD, digest, verify


def notices(source, lock):
    # Read the notices from the exact Git objects, independent of local changes.
    for name, root, names in (
        ("rust", source, ["COPYRIGHT", "LICENSE-APACHE", "LICENSE-MIT", "LICENSES",
                          "REUSE.toml", "license-metadata.json"]),
        ("llvm", source / "src/llvm-project",
         ["LICENSE.TXT", "llvm/LICENSE.TXT", "lld/LICENSE.TXT", "compiler-rt/LICENSE.TXT",
          "compiler-rt/lib/builtins/sm83/LICENSE"]),
    ):
        revision = lock[name]["commit"]
        data = subprocess.check_output(["git", "-C", root, "archive", revision, "--", *names])
        with tarfile.open(fileobj=io.BytesIO(data)) as files:
            for entry in files:
                if entry.isfile():
                    yield f"notices/{name}/{entry.name}", files.extractfile(entry).read()


def pack(first, second, source, archive):
    if first.samefile(second):
        raise ValueError("use two independent cold compiler exports")
    expected = {path.relative_to(first): digest(path) for path in first.rglob("*") if path.is_file()}
    verify(first, expected)
    # Older clean builds contained an empty host lib/self-contained directory.
    # Compare all files and reject links without including empty directories.
    other = {path.relative_to(second): digest(path) for path in second.rglob("*")
             if path.is_symlink() or not path.is_dir()}
    if expected != other:
        raise ValueError("cold compiler exports differ")
    lock = json.loads(Path("reference/rust-target.json").read_bytes())
    build = json.loads((first / BUILD / "stage1/rgb-toolchain.json").read_bytes())
    if any(build[tool] != lock[tool]["commit"] for tool in ("rust", "llvm")):
        raise ValueError("wrong Rust or LLVM revision")
    licenses = dict(notices(source, lock))
    with archive.open("xb") as out, gzip.GzipFile(filename="", mode="wb", fileobj=out,
                                                  mtime=0, compresslevel=3) as gz:
        with tarfile.open(fileobj=gz, mode="w|") as files:
            for name, data in sorted(licenses.items(), key=lambda item: Path(item[0])):
                info = tarfile.TarInfo(name)
                info.size = len(data)
                files.addfile(info, io.BytesIO(data))
            for name in sorted(expected):
                a, b = first / name, second / name
                if a.stat().st_mode != b.stat().st_mode:
                    raise ValueError(f"different compiler modes: {name}")
                info = tarfile.TarInfo(f"rust-z80/{name}")
                info.mode = 0o755 if a.stat().st_mode & 0o111 else 0o644
                info.size = a.stat().st_size
                with a.open("rb") as stream:
                    files.addfile(info, stream)
    print(json.dumps(dict(platform=PLATFORM, inputs_sha256=key(), archive_sha256=digest(archive)), indent=2))


if __name__ == "__main__":
    if len(sys.argv) != 5:
        raise SystemExit("Usage: pack-compiler.py FIRST_EXPORT SECOND_EXPORT RUST_SOURCE NEW_ARCHIVE")
    pack(*map(Path, sys.argv[1:]))
