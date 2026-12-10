"""Pin the exported Linux SM83 compiler independently of the disposable Cargo caches."""
from hashlib import file_digest, sha256
import json
from pathlib import Path
import shutil
import sys
import tarfile
from tempfile import TemporaryDirectory

from export_toolchain import BUILD, digest


PIN = Path("reference/pocket-compiler.json")
INPUTS = ("reference/rust-target.json", "tools/build-sm83-toolchain.sh",
          "tools/pocket/Dockerfile", "tools/pocket/export_toolchain.py",
          "tools/pocket/prepare-target.sh", "pocket/Cargo.lock",
          "examples/demo-rom/Cargo.lock", "examples/pressure-plate-rom/Cargo.lock",
          "examples/diagnostics/Cargo.lock")
PLATFORM = "linux/amd64"


def key(root=Path(".")):
    inputs = {name: digest(root / name) for name in INPUTS}
    return sha256(json.dumps([PLATFORM, inputs], sort_keys=True).encode()).hexdigest()


def restore(archive, dest, pin):
    if pin["platform"] != PLATFORM or pin["inputs_sha256"] != key():
        raise ValueError("compiler pin does not match the reviewed build inputs")
    if dest.exists() or dest.is_symlink():
        raise FileExistsError(dest)
    # Authenticate the entire archive, including both LLVM utilities, before unpacking.
    with archive.open("rb") as stream, TemporaryDirectory(dir=dest.parent) as tmp:
        if file_digest(stream, "sha256").hexdigest() != pin["archive_sha256"]:
            raise ValueError("wrong Pocket compiler archive SHA-256")
        stream.seek(0)
        with tarfile.open(fileobj=stream, mode="r|gz") as files:
            for member in files:
                path = Path(member.name)
                if (not member.isfile() or not path.parts or path.parts[0] not in ("rust-z80", "notices")
                        or ".." in path.parts or member.mode not in (0o644, 0o755)):
                    raise ValueError(f"unexpected compiler archive entry: {path}")
                out = Path(tmp) / path
                out.parent.mkdir(parents=True, exist_ok=True)
                with out.open("xb") as target, files.extractfile(member) as source:
                    shutil.copyfileobj(source, target)
                out.chmod(member.mode)
        compiler = Path(tmp) / "rust-z80"
        stage = compiler / BUILD / "stage1"
        build = json.loads((stage / "rgb-toolchain.json").read_bytes())
        lock = json.loads(Path("reference/rust-target.json").read_bytes())
        if any(build[tool] != lock[tool]["commit"] for tool in ("rust", "llvm")):
            raise ValueError("wrong Rust or LLVM revision")
        for tool in (stage / "bin/rustc", compiler / BUILD / "llvm/bin/llvm-nm",
                     compiler / BUILD / "llvm/bin/llvm-size"):
            if not tool.is_file() or not tool.stat().st_mode & 0o111:
                raise ValueError(f"missing compiler tool: {tool}")
        compiler.rename(dest)
    print("Restored the pinned Linux SM83 compiler.")


if __name__ == "__main__":
    if sys.argv[1:] == ["key"]:
        print(key())
    elif len(sys.argv) == 4 and sys.argv[1] == "restore":
        restore(Path(sys.argv[2]), Path(sys.argv[3]), json.loads(PIN.read_bytes()))
    else:
        raise SystemExit("Usage: compiler_cache.py key | restore ARCHIVE DEST")
