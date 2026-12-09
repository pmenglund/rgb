"""Exercise rejection paths against disposable copies of real scripted evidence."""
from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

from evidence import collect, load, verify


def rejected(directory, reason):
    try:
        verify(directory, 0)
    except ValueError as error:
        if reason in str(error):
            return
        raise
    raise ValueError(f"expected rejection for {reason}")


def write(path, value):
    path.write_text(json.dumps(value) + "\n")


with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp)
    (work / "raw").mkdir()
    collect(work, "inputs", 1, int(time.time()))
    verify(work / "share", 1)
    rejected(work / "share", "incorrect retention")
    dest = work / "copy"
    sample = work / "sample"
    sample.mkdir()
    (sample / "raw").symlink_to(Path(sys.argv[1]).resolve() / "raw")
    collect(sample, "complete", 0, int(time.time()))
    verify(sample / "share", 0)
    shutil.copytree(sample / "share", dest)
    extra = dest / "frame-5.bin"
    extra.write_bytes(b"private")
    rejected(dest, "unlisted")
    extra.unlink()
    report = dest / "manifest.json"
    original = load(report)
    write(report, {**original, "retention_days": 90})
    rejected(dest, "incorrect retention")
    write(report, original)
    mcp = dest / "mcp.json"
    saved = mcp.read_bytes()
    value = load(mcp)
    value["outcomes"][value["outcomes"].index(["step_frame", "forbidden"])][1] = "ok"
    write(mcp, value)
    rejected(dest, "corrupt mcp.json")
    changed = load(report)
    changed["files"]["mcp.json"] = sha256(mcp.read_bytes()).hexdigest()
    write(report, changed)
    rejected(dest, "missing authorization probe")
    mcp.write_bytes(saved)
    write(report, original)
    image = dest / "named/frame-5.png"
    saved = image.read_bytes()
    shutil.copyfile(dest / "named/frame-1.png", image)
    changed = load(report)
    changed["files"]["named/frame-5.png"] = sha256(image.read_bytes()).hexdigest()
    write(report, changed)
    rejected(dest, "picture differs from observation")
    image.write_bytes(saved)
    write(report, original)
    observation = dest / "named/frame-5.json"
    value = load(observation)
    value["machine"]["memory_sha256"] = "0" * 64
    write(observation, value)
    result = subprocess.run(["sh", "tools/pocket/replay.sh", "headless", dest / "named/replay.json"],
                            capture_output=True, text=True)
    if not result.returncode or "replay diverged at frame 5" not in result.stderr:
        raise ValueError("memory regression did not stop at frame 5")
print("Rejected incorrect retention, extra files, tampering, observer control and a changed memory digest.")
