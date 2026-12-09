"""Check the selected Linux PR recording before replaying either game on Mac."""
from hashlib import sha256
import os
from pathlib import Path
import subprocess
import sys

from evidence import ROLES, load, read, require, verify


def check_recording(bundle, revision, fixtures):
    report = verify(bundle, 0)
    require(report["revision"] == revision, "recording does not match the checked-out commit")
    require(report["platform"] == "Linux-x86_64", "expected a Linux PR recording")
    # verify() enforces every public case and verdict when this field is present.
    require("compatibility" in report, "missing PR compatibility results")
    for role in ROLES:
        replay = load(bundle / role / "replay.json")
        for suffix, field in ((".gb", "rom_sha256"), (".inspect.json", "descriptor_sha256")):
            path = fixtures / "inspection" / (role + suffix)
            require(sha256(read(path)).hexdigest() == replay[field], f"wrong local {role}{suffix}")


def main(bundle):
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    fixtures = Path(os.environ.get("RGB_POCKET_FIXTURES", "target/rgb-pocket/fixtures"))
    check_recording(bundle, revision, fixtures)
    print(f"Replaying Linux PR recording at {revision}.", flush=True)
    for role in ROLES:
        for mode in ("headless", "console"):
            print(f"{role} on {mode}", flush=True)
            subprocess.run(["sh", "tools/pocket/replay.sh", mode, bundle / role / "replay.json"], check=True)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("Usage: python3 -B tools/pocket/replay_pr.py BUNDLE")
    try:
        main(Path(sys.argv[1]))
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        raise SystemExit(f"PR replay stopped: {error}") from error
