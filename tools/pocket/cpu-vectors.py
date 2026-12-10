"""Stream pinned SingleStepTests cases into the emulator crate’s test adapter."""
import hashlib
import json
from pathlib import Path
import sys


def state(s):
    yield from (s[key] for key in ("a", "f"))
    for hi, lo in ("bc", "de", "hl"):
        yield s[hi] * 256 + s[lo]
    yield from (s["sp"], s["pc"], s["ime"], len(s["ram"]))
    for address, value in s["ram"]:
        yield address
        yield value


def trace(cycles):
    for address, value, pins in cycles:
        yield {"---": 0, "r-m": 1, "-wm": 2}[pins]
        if pins != "---":
            yield address
            yield value


root = Path(sys.argv[1])
files = sorted(root.glob("*.json"))
# Check the actual bytes, including local modifications, against the pinned Git tree.
entries = bytearray()
for file in files:
    data = file.read_bytes()
    blob = hashlib.sha1(b"blob " + str(len(data)).encode() + bytes(1) + data).digest()
    entries.extend(b"100644 " + file.name.encode() + bytes(1) + blob)
tree = hashlib.sha1(b"tree " + str(len(entries)).encode() + bytes(1) + entries).hexdigest()
if tree != "96b36b943aa941a637b066a0ebe1fc031a39a12d":
    sys.exit("SM83 v1 vector tree differs from the pinned revision")
if len(files) != 500:
    sys.exit("expected the 500 pinned v1 instruction files")
for file in files:
    # HALT and STOP use this suite's idle-cycle convention and need a real bus.
    if file.stem in ("10", "76"):
        continue
    for test in json.loads(file.read_text()):
        print(test["name"].replace(" ", "-"), *state(test["initial"]),
              *state(test["final"]), len(test["cycles"]) * 4, *trace(test["cycles"]))
