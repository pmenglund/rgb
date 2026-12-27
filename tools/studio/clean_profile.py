"""Exercise a paired development CLI in an empty home using authenticated offline caches."""
# SPDX-License-Identifier: MIT
import hashlib
import json
import os
from pathlib import Path
import shutil
import signal
import subprocess
import sys
import tempfile
import time

pair, archive = (Path(value).resolve(strict=True) for value in sys.argv[1:])
cli = pair / "Tools/bin/rgb"
pin = json.loads((Path(__file__).resolve().parents[2] / "reference/prebuilt.json").read_bytes())["aarch64-apple-darwin"]
assert archive.stat().st_size == pin["bytes"]
assert hashlib.sha256(archive.read_bytes()).hexdigest() == pin["sha256"]
os.umask(0o077)
with tempfile.TemporaryDirectory() as folder:
    home = Path(folder).resolve()
    env = dict(HOME=str(home), TMPDIR=str(home), PATH="/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin",
               CARGO_NET_OFFLINE="true", CARGO_HOME=str(Path.home() / ".cargo"),
               RGB_POCKET_APP=str(pair / "RGBPocket.app"))
    base = home / ".local/share/rgb/sm83"
    def run(*args, required=True):
        result = subprocess.run([cli, *args], cwd=home, env=env, capture_output=True, timeout=240)
        if required and result.returncode:
            raise RuntimeError(result.stderr.decode(errors="replace")[-700:])
        return result
    assert run("doctor", "--json", required=False).returncode != 0
    run("new", "--template", "blank", "studio-test")
    project = home / "studio-test"
    def inputs():
        return {path.relative_to(project): hashlib.sha256(path.read_bytes()).digest()
                for path in project.rglob("*") if path.is_file() and "target" not in path.parts}
    original = inputs()
    cache = base / "downloads"
    cache.mkdir(parents=True, mode=0o700, exist_ok=True)
    shutil.copyfile(archive, cache / pin["file"])
    with subprocess.Popen([cli, "setup", "--offline"], cwd=home, env=env, start_new_session=True,
                          stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL) as process:
        try:
            end = time.monotonic() + 20
            while not any(base.glob("*/verified")):
                assert process.poll() is None and time.monotonic() < end
                time.sleep(0.005)
        finally:
            if process.poll() is None:
                os.killpg(process.pid, signal.SIGTERM)
            process.wait(timeout=10)
        assert process.returncode != 0 and not (base / "rust-z80").exists()
    assert inputs() == original
    run("setup", "--offline")
    run("doctor", "--json")
    assert inputs() == original
    subprocess.run([cli, "test"], cwd=project, env=env, check=True, capture_output=True, timeout=180)
    print("Verified missing tools, real setup cancellation, unchanged project, offline retry, doctor and game test.")
