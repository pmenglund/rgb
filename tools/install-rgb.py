"""Verify and install an extracted RGB bundle into a fresh user directory."""
# SPDX-License-Identifier: MIT
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tempfile


def install():
    root = Path(__file__).resolve().parent
    manifest = (root / "bundle.json").read_bytes()
    bundle = json.loads(manifest)
    host = {("Darwin", "arm64"): "aarch64-apple-darwin",
            ("Linux", "x86_64"): "x86_64-unknown-linux-gnu"}.get((platform.system(), platform.machine()))
    if not host or bundle["host"] not in (host, "source"):
        raise ValueError("Choose the RGB archive for this host")
    prefix = Path.home() / ".local"
    link = prefix / "bin/rgb"
    base = prefix / "share/rgb"
    dest = base / ("cli-" + sha256(manifest).hexdigest()[:16])
    if os.path.lexists(link) or os.path.lexists(dest):
        raise ValueError(f"Refusing to replace an existing installation at {link} or {dest}")
    base.mkdir(mode=0o700, parents=True, exist_ok=True)
    link.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=base) as work:
        stage = Path(work) / "rgb"
        for name, checksum in bundle["files"].items():
            src = root / name
            if Path(name).is_absolute() or ".." in Path(name).parts or src.is_symlink():
                raise ValueError(f"Unexpected file {name}")
            target = stage / name
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(src, target)
            if sha256(target.read_bytes()).hexdigest() != checksum:
                raise ValueError(f"Checksum mismatch for {name}")
            target.chmod(0o700 if os.access(src, os.X_OK) else 0o600)
        (stage / "bundle.json").write_bytes(manifest)
        if bundle["host"] == "source":
            (stage / "bin").mkdir()
            subprocess.run(["rustc", "--edition=2021", "-O", "tools/new-game.rs",
                            "-o", "bin/rgb-new"], check=True, cwd=stage)
        stage.rename(dest)
    link.symlink_to(dest / "tools/rgb")
    print(f"Installed {link}. Run {link} setup, then {link} doctor.")


if __name__ == "__main__":
    try:
        install()
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(f"Installation failed: {error}")
