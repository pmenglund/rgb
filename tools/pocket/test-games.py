"""Compare a headless run with archived gameplay, never with timing adjusted after boot."""
from contextlib import contextmanager
from hashlib import sha256
import json
from pathlib import Path
import re
import signal
import subprocess
import sys


def load(path):
    return json.loads(Path(path).read_text())


def digest(data):
    return sha256(data).hexdigest()


BINARY, FIXTURES, OUT = map(Path, sys.argv[1:])
ROMS = {item["role"]: item for item in load("compatibility/rgb-pocket/production.json")["roms"]}
ROOM = load("demo/room.json")
VM_REVISION = Path("reference/vm-revision").read_text().strip()
LANTERN_BUILD = load(f"docs/journal/{VM_REVISION}/roms.json")["game"]
LANTERN = load("docs/journal/P01/comparison.json")["frames"]
PLATE = load("docs/journal/P02/replay.json")
PLATE_BUILD = load("docs/journal/V09/plate.json")["production"]
if len(LANTERN) != 66 or len(PLATE["checks"]) != 20 or len(PLATE["directions"]) != 19:
    sys.exit("incomplete gameplay oracle")


@contextmanager
def game(role):
    rom = ROMS[role]
    with subprocess.Popen([BINARY, FIXTURES / rom["file"]], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE) as child:
        def stalled(*_):
            child.kill()
            raise TimeoutError(f"{role} failed to deliver a frame in 10 seconds")

        signal.signal(signal.SIGALRM, stalled)

        def advance(mask):
            signal.alarm(10)
            child.stdin.write(f"{mask}\n".encode())
            child.stdin.flush()
            header = json.loads(child.stdout.readline())
            cells = child.stdout.read(360)
            rgb = child.stdout.read(160 * 144 * 3)
            signal.alarm(0)
            if (len(cells) != 360 or len(rgb) != 69120 or header["buttons"] != mask
                    or header["rom_sha256"] != rom["sha256"]):
                raise ValueError("invalid frame stream or cartridge identity")
            return header, cells, rgb

        try:
            yield advance
        finally:
            signal.alarm(0)
            if sys.exc_info()[0] is not None:
                child.kill()
            child.stdin.close()
            try:
                status = child.wait(timeout=5)
            except subprocess.TimeoutExpired:
                child.kill()
                raise
            if status and sys.exc_info()[0] is None:
                raise ValueError(f"{role} runner failed")


def ready(advance, role, mask=0):
    for _ in range(360):
        frame = advance(mask)
        header, cells, pixels = frame
        if role == "lantern-room":
            if digest(pixels) == LANTERN[0]["pixels_sha256"]:
                return frame
        elif header["lcdc"] == 0x91 and cells[8 * 20 + 9] == 8:
            return frame
    raise ValueError(f"{role} did not show the room")


class Mismatch(Exception):
    pass


def compare(label, index, frame, expected_map, expected_rgb):
    header, actual_map, rgb = frame
    actual = {**header, "map_sha256": digest(actual_map), "rgb_sha256": digest(rgb),
              "gray_sha256": digest(rgb[::3])}
    for kind, found, expected in (("map", actual_map, expected_map), ("rgb", rgb, expected_rgb)):
        if found != expected:
            folder = OUT / f"{label}-{index}"
            folder.mkdir()
            (folder / "actual.json").write_text(json.dumps(actual, indent=2))
            (folder / "expected.map").write_bytes(expected_map)
            (folder / "actual.map").write_bytes(actual_map)
            (folder / "expected.rgb").write_bytes(expected_rgb)
            (folder / "actual.rgb").write_bytes(rgb)
            raise Mismatch(index, kind)
    return actual


# Derive images independently of RGB Pocket's bitplane decoder from original artwork.
ART = re.findall(r'b"([0-3]{8})"', Path("examples/pressure-plate-rom/src/art.rs").read_text())
TILES = ROOM["tiles"] + [ART[i:i+8] for i in range(0, len(ART), 8)]
TERRAIN = bytes(ROOM["legend"][char] for row in ROOM["map"] for char in row)


def picture(cells):
    return bytes(255 - 85 * int(shade) for y in range(18) for dy in range(8)
                 for tile in cells[y*20:y*20+20] for shade in TILES[tile][dy] for _ in range(3))


def lantern_map(x, y, light):
    cells = bytearray(TERRAIN)
    lx, ly = ROOM["lantern"]
    cells[ly*20 + lx] = 3 + light
    cells[y*20 + x] = 2
    return bytes(cells)


def lantern(fault=None):
    with game("lantern-room") as advance:
        boot = ready(advance, "lantern-room")[0]
        advance(0)
        advance(0)
        records = []
        previous = lantern_map(*ROOM["player"], 0)
        for i, reference in enumerate(LANTERN):
            mask = reference["pad"]
            if fault == "shift" and i in (2, 3):
                mask = LANTERN[5-i]["pad"]
            header, cells, rgb = advance(mask)
            if fault == "pixel" and i == 4:
                rgb = bytes([rgb[0] ^ 1]) + rgb[1:]
            _, x, y, _, light, _ = reference["state"]
            mapped = lantern_map(x, y, light)
            pixels = picture(previous)
            if digest(mapped) != reference["map_sha256"] or digest(pixels) != reference["pixels_sha256"]:
                raise ValueError(f"archived Lantern expectation changed at {i}")
            if header["vblank_interrupts"] != 1 or not 144 <= header["irq_line"] <= 153:
                raise ValueError(f"unexpected VBlank service at {i}: {header}")
            records.append(compare(fault or "lantern", i, (header, cells, rgb), mapped, pixels))
            previous = mapped
        return {"ready": boot, "pyboy_boot": LANTERN_BUILD["boot_frame"],
                "frames": records}


def held_start():
    with game("lantern-room") as advance:
        first = ready(advance, "lantern-room", 1)
        start = lantern_map(*ROOM["player"], 0)
        moved = lantern_map(7, 8, 0)
        return [compare("held", 0, first, start, picture(start)),
                compare("held", 1, advance(1), moved, picture(start)),
                compare("held", 2, advance(1), moved, picture(moved))]


def plate():
    with game("pressure-plate") as advance:
        boot = ready(advance, "pressure-plate")[0]
        checks = []
        frames = []
        previous = None
        for i, item in enumerate(PLATE["checks"]):
            cells = bytearray(TERRAIN)
            cells[9::20] = bytes([1] * 18)
            cells[8*20+9] = 8 + item["door_open"]
            cells[9*20+7] = 10 + item["door_open"]
            x, y = item["player"]
            cells[20*y+x] = 2
            pixels = picture(cells)
            if digest(pixels[::3]) != item["screen_sha256"]:
                raise ValueError(f"archived Pressure Plate expectation changed at {i}")
            mask = 0 if i == 0 else 1 << ["right", "left", "up", "down"].index(PLATE["directions"][i-1])
            # The first held interval samples the button. The second writes
            # the new map during VBlank. The third shows the new picture.
            for tick in range(3 if i == 0 else 5):
                mapped = previous[0] if i and tick == 0 else cells
                visible = previous[1] if i and tick < 2 else pixels
                frames.append(compare("plate", len(frames), advance(mask), mapped, visible))
            checks.append({**frames[-1], "checkpoint": item["checkpoint"]})
            previous = cells, pixels
            if i:
                for _ in range(3):
                    frames.append(compare("plate", len(frames), advance(0), cells, pixels))
        return {"ready": boot, "pyboy_boot": PLATE_BUILD["boot_frame"], "checks": checks, "frames": frames}


report = {"lantern": lantern(), "held": held_start(), "plate": plate(), "rejected": {}}
for fault, expected in [("pixel", (4, "rgb")), ("shift", (3, "map"))]:
    try:
        lantern(fault)
    except Mismatch as mismatch:
        if mismatch.args != expected:
            raise
        report["rejected"][fault] = mismatch.args
    else:
        raise ValueError(f"{fault} unexpectedly passed")
(OUT / "games.json").write_text(json.dumps(report, indent=2) + "\n")
print("Verified 66 Lantern frames, held startup, 20 Pressure Plate checkpoints and both fault controls.")
