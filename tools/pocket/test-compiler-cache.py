"""Exercise compiler restore and PR fallback without a real token, network or compiler."""
import io
import json
from pathlib import Path
import os
import runpy
import shutil
import subprocess
import tarfile
from tempfile import TemporaryDirectory

from compiler_cache import BUILD, INPUTS, PIN, PLATFORM, digest, key, restore


def make_archive(path, extra=None, *, revision=None):
    lock = json.loads(Path("reference/rust-target.json").read_bytes())
    meta = {"rust": revision or lock["rust"]["commit"], "llvm": lock["llvm"]["commit"]}
    root = Path("rust-z80") / BUILD
    with tarfile.open(path, "w:gz") as files:
        for name in ("stage1/bin/rustc", "llvm/bin/llvm-nm", "llvm/bin/llvm-size",
                     "stage1/rgb-toolchain.json"):
            entry = tarfile.TarInfo(str(root / name))
            data = json.dumps(meta).encode() if name.endswith(".json") else b"test"
            entry.mode = 0o755
            entry.size = len(data)
            files.addfile(entry, io.BytesIO(data))
        if extra:
            files.addfile(extra)
    return dict(platform=PLATFORM, inputs_sha256=key(), archive_sha256=digest(path))


def rejected(pin):
    try:
        restore(archive, dest, pin)
    except (ValueError, FileExistsError):
        if dest.exists():
            raise AssertionError("partial compiler was installed")
        return
    raise AssertionError("invalid compiler archive accepted")


with TemporaryDirectory() as scratch:
    base = Path(scratch).resolve()
    dest, archive = base / "toolchain", base / "compiler.tar.gz"
    pin = make_archive(archive)
    restore(archive, base / "installed", pin)
    if (base / "installed" / BUILD / "stage1/bin/rustc").read_bytes() != b"test":
        raise AssertionError("compiler missing")
    # Run the real packer without requiring Git or an LLVM checkout offline.
    # Stand in only for the Git reads of upstream notices.
    pack = runpy.run_path("tools/pocket/pack-compiler.py")["pack"]
    pack.__globals__["notices"] = lambda source, lock: [("notices/rust/COPYRIGHT", b"notice")]
    first, second = base / "installed", base / "second"
    shutil.copytree(first, second)
    packed = base / "packed.tar.gz"
    pack(first, second, None, packed)
    restore(packed, base / "roundtrip", dict(pin, archive_sha256=digest(packed)))
    for path in first.rglob("*"):
        if path.is_file():
            copy = base / "roundtrip" / path.relative_to(first)
            if digest(path) != digest(copy) or path.stat().st_mode != copy.stat().st_mode:
                raise AssertionError("packaging changed the compiler")
    (second / BUILD / "llvm/bin/llvm-size").write_bytes(b"changed")
    try:
        pack(first, second, None, base / "mismatch.tar.gz")
    except ValueError:
        pass
    else:
        raise AssertionError("packed two different exports")

    rejected(dict(pin, platform="linux/arm64"))
    rejected(dict(pin, inputs_sha256="0" * 64))
    archive.write_bytes(b"invalid")
    rejected(pin)
    rejected(make_archive(archive, revision="0" * 40))
    for name in ("rust-z80/../../escape", "/escape", "other/credential", f"rust-z80/{BUILD}/stage1/bin/rustc"):
        rejected(make_archive(archive, tarfile.TarInfo(name)))
    for kind in (tarfile.SYMTYPE, tarfile.LNKTYPE, tarfile.FIFOTYPE):
        entry = tarfile.TarInfo("rust-z80/link")
        entry.type = kind
        entry.linkname = "../outside"
        rejected(make_archive(archive, entry))

    # Only the reviewed tree participates in the key, including each lockfile.
    for name in INPUTS:
        target = base / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(name, target)
    for name in INPUTS:
        target = base / name
        target.write_bytes(b"changed")
        if key(base) == key():
            raise AssertionError(f"ignored {name}")
        shutil.copyfile(name, target)
    for name in ("compiler_cache.py", "export_toolchain.py", "prepare-pr.sh"):
        shutil.copyfile(Path("tools/pocket") / name, base / "tools/pocket" / name)
    (base / "tools/pocket/ci.sh").write_text("""set -eu
test -z "${GH_TOKEN+x}"
test "$1" = prepare
test "$2" = "$RUNNER_TEMP/work"
if [ -n "$3" ]; then test -f "$3"; echo hit; else echo cold; fi
""")
    gh = base / "gh"
    gh.write_text("""#!/bin/sh
set -eu
test "$GH_TOKEN" = dummy
test "$1 $2 $3 $4 $5 $6 $7 $8" = 'release download pocket-sm83-linux-09f8570-v1 --repo pmenglund/rgb --pattern sm83-linux-amd64.tar.gz --dir'
touch "$RUNNER_TEMP/called" "$9/sm83-linux-amd64.tar.gz"
test "$AVAILABLE" = yes
""")
    gh.chmod(0o755)
    (base / PIN).write_text(json.dumps(pin))
    for token, available, stale, called, result in (
            ("dummy", "yes", False, True, "hit"), ("dummy", "no", False, True, "cold"),
            ("", "yes", False, False, "cold"), ("dummy", "yes", True, False, "cold")):
        if stale:
            (base / INPUTS[0]).write_bytes(b"stale")
        marker = base / "called"
        marker.unlink(missing_ok=True)
        env = dict(PATH=f"{base}:{os.environ['PATH']}", GH_TOKEN=token, AVAILABLE=available, RUNNER_TEMP=str(base))
        cmd = ["sh", "tools/pocket/prepare-pr.sh", base / "work"]
        log = subprocess.check_output(cmd, env=env, cwd=base, text=True)
        if marker.exists() != called or log.splitlines()[-1] != result:
            raise AssertionError((called, result, log))
print("Verified compiler cache identity, archive rejection, token scope and cold fallback.")
