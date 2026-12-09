"""Opt-in local comparison only. Never emit paths, titles, bytes or game hashes."""
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import sys

from comparison import compare, require

ROOT = Path(__file__).resolve().parents[2]


def external(path, limit):
    path = path.resolve(strict=True)
    require(not path.is_relative_to(ROOT), "input inside checkout")
    fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    with os.fdopen(fd, "rb") as file:
        info = os.fstat(fd)
        require(stat.S_ISREG(info.st_mode) and info.st_size <= limit, "invalid file")
        data = file.read(limit + 1)
        require(len(data) == info.st_size, "changed file")
        return data


def play(probe, directory, case):
    keys = {"authorized", "rom", "system", "sha256", "inputs", "pyboy_boot_ticks", "checkpoints"}
    require(type(case) is dict and set(case) == keys and case["authorized"] is True, "authorization")
    require(case["system"] in ("DMG","CGB") and isinstance(case["rom"], str) and case["rom"], "case")
    require(re.fullmatch("[0-9a-f]{64}", case["sha256"]), "digest")
    points = case["checkpoints"]
    require(type(case["inputs"]) is list and type(points) is list and points and
            all(type(n) is int and 1 <= n <= len(case["inputs"]) for n in points)
            and sorted(set(points)) == points, "checkpoints")
    try:
        rom = external(directory / case["rom"], 131072)
    except FileNotFoundError:
        return "pending (file unavailable)"
    if sha256(rom).hexdigest() != case["sha256"]:
        return "blocked (digest mismatch before play)"
    return playback(probe, rom, case)


def playback(probe, rom, case):
    # Isolate the native reference emulator, including its logging. Give it
    # only the verified bytes and the comparison parameters, never the path.
    params = {k: case[k] for k in ("sha256", "system", "inputs", "pyboy_boot_ticks", "checkpoints")}
    proc = subprocess.run([sys.executable, "-B", __file__, probe, "--worker"],
                          input=json.dumps(params).encode() + b"\n" + rom,
                          capture_output=True, timeout=150)
    require(proc.returncode == 0, "worker failed")
    point = int(proc.stdout)
    require(point == 0 or point in case["checkpoints"], "worker result")
    if point:
        return f"fail (first differing checkpoint {point})"
    return f'pass ({len(case["checkpoints"])} checkpoints)'


def worker():
    case = json.loads(sys.stdin.buffer.readline(262145))
    rom = sys.stdin.buffer.read(131073)
    require(len(rom) <= 131072, "file size")
    output = os.dup(1)
    os.dup2(2, 1)
    pocket, reference = compare(sys.argv[1], rom, case)
    for n in case["checkpoints"]:
        if pocket[n-1]["rgb"] != reference[n-1]["rgb"]:
            os.write(output, str(n).encode())
            return 0
    os.write(output, b"0")
    return 0


def main():
    require(not os.environ.get("CI"), "local use only")
    if sys.argv[2:] == ["--worker"]:
        return worker()
    path = Path(os.fsdecode(sys.stdin.buffer.read(4097))).resolve(strict=True)
    manifest = json.loads(external(path, 262144))
    require(set(manifest) == {"version", "cases"} and manifest["version"] == 1 and
            type(manifest["cases"]) is list and 1 <= len(manifest["cases"]) <= 64, "manifest")
    failed = False
    for index, case in enumerate(manifest["cases"], 1):
        try:
            result = play(sys.argv[1], path.parent, case)
        except Exception:
            result = "blocked (invalid or unsupported case)"
        print(f"Case {index} {result}")
        failed |= not result.startswith("pass ")
    return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Exception:
        sys.exit("Private comparison requires a valid external manifest.")
