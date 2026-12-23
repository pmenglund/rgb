"""Check a private manual Chromatic observation against the exact Arcade build.

This tool never connects to a device and cannot authorize or perform a write.
"""

from hashlib import sha256
import json
import os
from pathlib import Path
import re
import stat
import sys

EVENTS = {
    "lost-raven": ["music", "next_room"],
    "pressure-plate": ["open", "cross"],
    "lantern-room": ["lit"],
}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def read(path, limit):
    fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    with os.fdopen(fd, "rb") as stream:
        info = os.fstat(fd)
        require(stat.S_ISREG(info.st_mode) and 0 < info.st_size <= limit, "invalid file type or size")
        data = stream.read(limit + 1)
        require(len(data) == info.st_size, "file changed while reading")
        return data


def events(games, battery):
    yield "menu.row_one"
    for game in games:
        for event in [*EVENTS[game], "return", "silent_menu"]:
            yield f"{game}.{event}"
    yield "reset.row_one"
    if battery:
        yield "power_cycle.row_one"
        for game in games:
            for event in ("cancel_new", "resume", "progress", "return"):
                yield f"{game}.{event}"


def check(manifest_path, record_path):
    manifest = json.loads(read(manifest_path, 512 * 1024))
    rom = read(manifest_path.with_name("rgb-multicart.gbc"), 524288)
    record = json.loads(read(record_path, 256 * 1024))
    identity = sha256(rom).hexdigest()
    require(len(rom) == 524288 and identity == manifest["rom_sha256"] == record["rom_sha256"]
            == record["readback_sha256"], "full cartridge readback must match the candidate")
    battery = manifest["save"]
    require(type(battery) is bool and rom[0x147:0x14a] ==
            (bytes([27, 4, 2]) if battery else bytes([25, 4, 0])), "wrong mapper")
    games = manifest["games"]
    require(isinstance(games, list) and 2 <= len(games) == len(set(games)) <= 3
            and set(games) <= EVENTS.keys() and record["games"] == games, "wrong menu")
    require(record["version"] == 1 and record["device"] == "Chromatic"
            and all(isinstance(record[k], str) and record[k].strip() for k in
                    ("model", "firmware", "cartridge", "capture_method", "operator_steps")),
            "missing device or manual procedure")
    require(type(record["missing_frames"]) is int and record["missing_frames"] == 0
            and record["first_difference"] is None, "incomplete capture or reported difference")
    rows = record["observations"]
    require([row["event"] for row in rows] == list(events(games, battery)), "missing or reordered event")
    previous = -1
    for row in rows:
        require(row["matches"] is True and type(row["time_ms"]) is int
                and previous < row["time_ms"], "observation mismatch or invalid timestamp")
        previous = row["time_ms"]
        name = row["file"]
        require(re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9_.-]{0,100}", name), "invalid capture name")
        data = read(record_path.with_name(name), 32 * 1024 * 1024)
        require(sha256(data).hexdigest() == row["sha256"], "capture hash changed")
    return dict(manual="observations_verified", battery="observations_verified" if battery else "pending",
                unattended="pending", nintendo="pending", rom_sha256=identity, events=len(rows))


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("Usage: check-arcade-hardware.py MANIFEST RECORD")
    try:
        print(json.dumps(check(Path(sys.argv[1]), Path(sys.argv[2]))))
    except (OSError, KeyError, ValueError, TypeError) as error:
        sys.exit(f"Arcade evidence rejected: {error}")
