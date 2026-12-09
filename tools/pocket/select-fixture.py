"""Choose only known local fixtures, using both identities in the replay."""
from hashlib import sha256
import json
from pathlib import Path
import sys

replay, fixtures = map(Path, sys.argv[1:])
if replay.is_symlink() or not replay.is_file() or replay.stat().st_size > 8 * 1024 * 1024:
    raise SystemExit("Invalid replay file.")
record = json.loads(replay.read_bytes())


def digest(path, limit):
    if not path.is_file() or path.is_symlink() or path.stat().st_size > limit:
        return None
    return sha256(path.read_bytes()).hexdigest()


for name in ("lantern-room", "pressure-plate", "inspection/named", "inspection/faulty", "inspection/extended"):
    rom = fixtures / (name + ".gb")
    descriptor = rom.with_suffix(".inspect.json")
    if (digest(rom, 131072) == record["rom_sha256"] and record["rom_sha256"]
            and digest(descriptor, 65536) == record["descriptor_sha256"]):
        print(rom.absolute())
        break
else:
    raise SystemExit("No local cartridge and descriptor match this replay.")
