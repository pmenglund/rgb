"""Install a pinned SM83 compiler without running archive-supplied installers."""
# SPDX-License-Identifier: MIT
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tarfile
import tempfile

from managed_tools import digest, owned


def download(pin, path):
    if not shutil.which("curl"):
        raise ValueError("Install curl to download the SM83 compiler or use rgb setup --from-source")
    url = f"https://github.com/pmenglund/rgb/releases/download/{pin['release']}/{pin['file']}"
    print(f"Downloading {pin['file']} from GitHub", flush=True)
    try:
        subprocess.run(["curl", "-q", "--fail", "--location", "--proto", "=https", "--proto-redir",
                        "=https", "--retry", "2", "--max-time", "600", "--max-filesize", str(pin["bytes"]),
                        "--output", path, url], check=True, timeout=1900)
    except subprocess.SubprocessError as error:
        raise ValueError("Compiler download failed. Retry setup or use rgb setup --from-source") from error


def unpack(stream, work, host):
    prefix = f"rust-z80/build/{host}/"
    allowed = {prefix + "llvm/bin/llvm-" + name for name in ("nm", "size", "objdump")}
    remaining = 2 * 1024**3
    with tarfile.open(fileobj=stream, mode="r|gz") as files:
        for count, entry in enumerate(files, start=1):
            name = entry.name
            remaining -= entry.size
            if (not entry.isfile() or entry.issparse() or entry.mode not in (0o644, 0o755)
                    or count > 10000 or remaining < 0 or entry.size < 0
                    or any(part in ("", ".", "..") for part in name.split("/"))
                    or not (name.startswith(("notices/", prefix + "stage1/")) or name in allowed)):
                raise ValueError(f"Unexpected SM83 archive entry: {name!r}")
            path = work / name
            path.parent.mkdir(parents=True, exist_ok=True)
            with path.open("xb") as out, files.extractfile(entry) as src:
                shutil.copyfileobj(src, out)
            path.chmod(entry.mode)


def verify(work, host, lock):
    compiler = work / "rust-z80"
    build = compiler / "build" / host
    stage = build / "stage1"
    manifest = json.loads((stage / "rgb-toolchain.json").read_bytes())
    if any(manifest[name] != lock[name]["commit"] for name in ("rust", "llvm")):
        raise ValueError("Wrong SM83 compiler revisions")
    checksums = manifest["checksums"].splitlines()
    if not any(line.endswith("  bin/rustc") for line in checksums):
        raise ValueError("Missing compiler checksum")
    for line in checksums:
        checksum, filename = line.split("  ", 1)
        if (not filename.startswith(("bin/", "lib/")) or ".." in filename.split("/")
                or digest(stage / filename) != checksum):
            raise ValueError("Invalid SM83 compiler checksum")
    for name in ("rust/COPYRIGHT", "rust/LICENSE-APACHE", "rust/LICENSE-MIT", "llvm/LICENSE.TXT",
                 "llvm/compiler-rt/lib/builtins/sm83/LICENSE"):
        if not (work / "notices" / name).stat().st_size:
            raise ValueError(f"Empty compiler notice: {name}")
    rustc = stage / "bin/rustc"
    for tool in (rustc, build / "llvm/bin/llvm-nm", build / "llvm/bin/llvm-size"):
        if not tool.is_file() or not os.access(tool, os.X_OK):
            raise ValueError(f"Missing compiler executable: {tool}")
    if not any((stage / "lib/rustlib" / lock["target"] / "lib").glob("libcore-*.rlib")):
        raise ValueError("Missing SM83 core library")
    version = subprocess.check_output([rustc, "-vV"], text=True, timeout=30).splitlines()
    sysroot = subprocess.check_output([rustc, "--print", "sysroot"], text=True, timeout=30).strip()
    if (f"host: {host}" not in version or f"commit-hash: {lock['rust']['commit']}" not in version
            or not stage.samefile(sysroot)):
        raise ValueError("Wrong SM83 compiler host, commit or sysroot")
    (work / "notices").rename(compiler / "notices")
    return compiler


def install(root, home, host, lock, offline):
    pins = json.loads((root / "reference/prebuilt.json").read_bytes())
    pin = pins[host]
    if (any(pins[name] != lock[name]["commit"] for name in ("rust", "llvm"))
            or not re.fullmatch(r"[a-z0-9-]+\.tar\.gz", pin["file"])
            or not re.fullmatch("[a-z0-9-]+", pin["release"])
            or not re.fullmatch("[0-9a-f]{64}", pin["sha256"])
            or not 0 < pin["bytes"] <= 512 * 1024**2):
        raise ValueError("SM83 compiler download does not match the target lock")
    cache = home / "downloads"
    cache.mkdir(mode=0o700, exist_ok=True)
    owned(cache)
    archive = cache / pin["file"]
    missing = not os.path.lexists(archive)
    if missing and offline:
        raise ValueError(f"Missing cached compiler at {archive}. Rerun rgb setup without --offline")
    with tempfile.TemporaryDirectory(dir=home) as tmp:
        work = Path(tmp)
        source = work / "download" if missing else archive
        if missing:
            download(pin, source)
        owned(source, directory=False)
        # Hash a private copy of the cache to avoid extracting a file that can
        # change between authentication and decompression.
        if source.stat().st_size != pin["bytes"]:
            raise ValueError(f"Wrong SM83 archive length: {source}")
        private = work / "verified"
        with source.open("rb") as src, private.open("xb+") as stream:
            checksum = hashlib.sha256()
            for chunk in iter(lambda: src.read(1024 * 1024), b""):
                checksum.update(chunk)
                stream.write(chunk)
                if stream.tell() > pin["bytes"]:
                    raise ValueError("SM83 compiler archive grew during verification")
            if checksum.hexdigest() != pin["sha256"] or stream.tell() != pin["bytes"]:
                raise ValueError(f"Wrong SM83 archive SHA-256: {source}")
            stream.seek(0)
            try:
                unpack(stream, work, host)
            except (tarfile.TarError, EOFError) as error:
                raise ValueError("Invalid SM83 compiler archive") from error
        compiler = verify(work, host, lock)
        if missing:
            os.link(private, archive)
        compiler.rename(home / "rust-z80")
    print(f"Installed verified SM83 compiler for {host}", flush=True)
