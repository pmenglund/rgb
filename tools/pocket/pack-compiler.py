"""Pack verified SM83 exports. This script never uploads them."""
import gzip
import io
import json
from pathlib import Path
import subprocess
import sys
import tarfile

from compiler_cache import PLATFORM, key
from export_toolchain import BUILD, SOURCE_LINKS, digest, verify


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
    for name in expected:
        if (first / name).stat().st_mode != (second / name).stat().st_mode:
            raise ValueError(f"different compiler modes: {name}")
    write_archive(first, expected, source, lock, archive)
    print(json.dumps(dict(platform=PLATFORM, inputs_sha256=key(), archive_sha256=digest(archive)), indent=2))


def write_archive(root, paths, source, lock, archive):
    licenses = dict(notices(source, lock))
    with archive.open("xb") as out, gzip.GzipFile(filename="", mode="wb", fileobj=out,
                                                  mtime=0, compresslevel=3) as gz:
        with tarfile.open(fileobj=gz, mode="w|") as files:
            for name, data in sorted(licenses.items(), key=lambda item: Path(item[0])):
                info = tarfile.TarInfo(name)
                info.size = len(data)
                files.addfile(info, io.BytesIO(data))
            for name in sorted(paths):
                a = root / name
                info = tarfile.TarInfo(f"rust-z80/{name}")
                info.mode = 0o755 if a.stat().st_mode & 0o111 else 0o644
                info.size = a.stat().st_size
                with a.open("rb") as stream:
                    files.addfile(info, stream)


def pack_mac(source, archive):
    """Take only the clean stage-1 sysroot, LLVM utilities and pinned notices."""
    source = source.resolve()
    build = source / "build/aarch64-apple-darwin"
    stage = build / "stage1"
    lock = json.loads(Path("reference/rust-target.json").read_bytes())
    manifest = json.loads((stage / "rgb-toolchain.json").read_bytes())
    for name, directory in (("rust", source), ("llvm", source / "src/llvm-project")):
        revision = subprocess.check_output(["git", "-C", directory, "rev-parse", "HEAD"], text=True).strip()
        if manifest[name] != revision or revision != lock[name]["commit"]:
            raise ValueError(f"unexpected {name} revision")
        if subprocess.check_output(["git", "-C", directory, "status", "--porcelain",
                                    "--untracked-files=all", "--ignore-submodules=none"]):
            raise ValueError(f"package only a clean {name} checkout")
    subprocess.run(["shasum", "-a", "256", "-c", "-"], cwd=stage,
                   input=manifest["checksums"], text=True, check=True)
    paths = [build / "llvm/bin" / tool for tool in ("llvm-nm", "llvm-size", "llvm-objdump")]
    for path in stage.rglob("*"):
        # Stage 0 copies its own Mac sanitizer runtimes into stage 1. They
        # are not linked by the compiler or used to build Game Boy ROMs.
        if path.parent == stage / "lib" and path.match("librustc-beta_rt.*.dylib"):
            continue
        if path.is_symlink() and path.relative_to(build) in SOURCE_LINKS:
            continue
        if path.is_symlink() or not path.is_dir():
            paths.append(path)
    for path in paths:
        if not path.is_file() or path.resolve() != path:
            raise ValueError(f"unexpected compiler entry: {path}")
        data = path.read_bytes()
        # std::env docs at the pinned Rust revision include two fictitious
        # Unix paths (library/std/src/env.rs:618,680). Only omit these exact
        # documentation literals from the scan. Archive the original bytes.
        if path.match("libstd-*.rmeta"):
            data = data.replace(b'"/home/xyz/bin"', b"").replace(b"`/home/you`", b"")
        if any(marker in data for marker in (b"/Users/", b"/var/folders/", b"/home/")):
            raise ValueError(f"check for private build paths in {path}")
        if data.startswith(b"\xcf\xfa\xed\xfe"):
            subprocess.run(["codesign", "--verify", "--strict", path], check=True)
    write_archive(source, [p.relative_to(source) for p in paths], source, lock, archive)
    print(json.dumps(dict(file=archive.name, bytes=archive.stat().st_size, sha256=digest(archive)), indent=2))


if __name__ == "__main__":
    if len(sys.argv) == 4 and sys.argv[1] == "--macos":
        pack_mac(Path(sys.argv[2]), Path(sys.argv[3]))
        sys.exit(0)
    if len(sys.argv) != 5:
        raise SystemExit("Usage: pack-compiler.py FIRST_EXPORT SECOND_EXPORT RUST_SOURCE NEW_ARCHIVE")
    pack(*map(Path, sys.argv[1:]))
