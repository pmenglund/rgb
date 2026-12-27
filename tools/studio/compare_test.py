"""Verify offline replay comparisons from two private synthetic door captures."""
# SPDX-License-Identifier: MIT
from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

root = Path(sys.argv[1]).resolve(strict=True)
runner = Path("pocket/target/debug/studio-compare").resolve(strict=True)
original, = (root / "Builds").glob("aacf2b*")
repaired, = (root / "Builds").glob("469883*")
recording = root / "Replays" / original.name


def hashes():
    return {p: sha256(p.read_bytes()).digest() for d in (original, repaired, recording)
            for p in d.rglob("*") if p.is_file()}


before = hashes()
for case in ("repaired", "still-closed", "wrong-build", "missing-input", "initial-save", "missing-candidate"):
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory).resolve()
        replay = path / "recording"
        candidate = path / "candidate"
        candidate.mkdir(mode=0o700)
        shutil.copytree(recording, replay)
        for name in ("game.gb", "game.inspect.json"):
            src = original if case == "still-closed" else repaired
            if case != "missing-candidate" or name != "game.gb":
                shutil.copyfile(src / name, candidate / name)
                (candidate / name).chmod(0o600)
        if case in ("missing-input", "initial-save"):
            file = replay / "replay.json"
            record = json.loads(file.read_bytes())
            if case == "missing-input":
                record["inputs"].pop(0)
            else:
                record["initial_save_sha256"] = "1" * 64
            file.write_text(json.dumps(record))
        base = repaired if case == "wrong-build" else original
        check = subprocess.run([runner, base, replay, candidate], capture_output=True)
        if case in ("repaired", "still-closed"):
            assert check.returncode == 0, check.stderr
            report = json.loads(check.stdout)
            assert report["pass"] == (case == "repaired")
            assert report["before"] == report["after"] == 16
            samples = report["samples"]
            assert samples["mode"] == "inspection" and (samples["first"], samples["last"]) == (1, 56)
            assert samples["sprites"] == samples["peak_line"] == [0, 0]
            assert all(0 < address <= 65535 for address in samples["min_sp"])
            assert report["crossed"] and report["clear"] == report["pass"]
        else:
            assert check.returncode != 0, case
        assert hashes() == before
        print("Verified", case)
