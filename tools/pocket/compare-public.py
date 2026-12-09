"""Run only the reviewed DMG cases and emit a separate per-platform dashboard."""
from hashlib import sha256
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import zlib

from comparison import compare, require

PROBE, INPUT, OUT = map(Path, sys.argv[1:])
MANIFEST = Path("compatibility/rgb-pocket/dmg.json")
PLAN = json.loads(MANIFEST.read_bytes())


def checked(path, digest):
    require(path.is_file() and not path.is_symlink() and path.stat().st_size <= 131072,
            f"missing or invalid fixture {path.name}")
    data = path.read_bytes()
    require(sha256(data).hexdigest() == digest, f"wrong digest for {path.name}")
    return data


def acid_reference(case):
    # This exact, hash-pinned PNG uses unfiltered, two-bit grayscale rows.
    png = checked(INPUT / "reference-dmg.png", case["reference_png_sha256"])
    offset, stream = 8, bytearray()
    while offset < len(png):
        size, kind = struct.unpack_from(">I4s", png, offset)
        if kind == b"IDAT":
            stream.extend(png[offset+8:offset+8+size])
        offset += size + 12
    rows = zlib.decompress(stream)
    require(len(rows) == 144*41 and not any(rows[::41]), "unexpected reference format")
    rgb = bytes(85 * ((byte >> shift) & 3) for y in range(144)
                for byte in rows[y*41+1:(y+1)*41] for shift in (6, 4, 2, 0) for _ in range(3))
    require(sha256(rgb).hexdigest() == case["rgb"], "wrong reference pixels")


def expected_image(name, active):
    def color(x, y):
        if name == "window":
            edge = 64 if active else 80
            if y >= 48 and x >= edge:
                return 0 if ((x-edge)//8) % 2 else 3
            return 1 + ((x+(5 if active else 1))//8) % 2
        if name == "sprites":
            if 64 <= y < 72:
                if not active and 72 <= x < 80:
                    return 3
                if 76 <= x < 84:
                    return 2
            return 0
        if x >= 8 or y >= 8:
            return 0
        return 3 if active else (1 if name == "interrupts" else 2)
    return sha256(bytes(255 - 85*color(x,y) for y in range(144) for x in range(160) for _ in range(3))).hexdigest()


def assess(case, rows, system, regular=None):
    name = case["id"]
    count = len(case["inputs"]) if "inputs" in case else case["frames"]
    require(len(rows) == count and count >= 2, "incomplete comparison")
    if system == "pocket":
        require(all(r["startup"] == PLAN["startup"] and r["frame"] == i
                    for i,r in enumerate(rows,1)), "wrong frame or startup")
    if case["kind"] == "registers":
        require(all(r["pc"] == case["pc"] and r["registers"] == case["registers"] for r in rows[-2:]),
                "terminal PC or Fibonacci registers differ")
    elif case["kind"] == "image":
        require(all(r["rgb"] == case["rgb"] for r in rows[-2:]), "reference image differs")
    elif case["kind"] == "game":
        for frame, values in case["checkpoints"].items():
            require(rows[int(frame)-1]["bytes"] == values, f"gameplay differs at frame {frame}")
    else:
        images = [expected_image(name, active) for active in (False, True)]
        for frame, row in enumerate(rows, 1):
            require(row["rgb"] == regular[frame-1]["rgb"], f"inspection changed frame {frame}")
            if frame < 2:
                continue
            active = frame % 2 == 1 if name == "interrupts" else bool(case["inputs"][frame-2] & 1)
            if frame >= case["first_pixel_check"][system]:
                require(row["rgb"] == images[active], f"wrong diagnostic image at frame {frame}")
            if system == "pocket":
                if name == "interrupts":
                    require(row["vblank_irq"] == regular[frame-1]["vblank_irq"] == frame - 1,
                            f"wrong VBlank interrupt count at frame {frame}")
                game = row["game"]
                require(game["available"] and game["game_update"] == frame - 2 and
                        game["objects"][name][case["field"]]["value"] == case["values"][active],
                        f"wrong publication at frame {frame}")


def run(case, result):
    name = case["id"]
    base = INPUT
    descriptor = None
    regular = (None, None)
    if case["kind"] == "diagnostic":
        base = Path(os.environ.get("RGB_POCKET_DIAGNOSTICS", INPUT / "diagnostics"))
        descriptor = json.loads(checked(base / (name+".inspect.json"), case["descriptor_sha256"]))
        plain = checked(base / (name+"-regular.gb"), case["regular_sha256"])
        regular = compare(PROBE, plain, {**case, "sha256": case["regular_sha256"]})
    if case["kind"] == "image":
        acid_reference(case)
    rows = compare(PROBE, checked(base / case["rom"], case["sha256"]), case, descriptor)
    for i, system in enumerate(("pocket", "pyboy")):
        trace = rows[i]
        result[system] = {"status": "pass", "last": trace[-1]}
        if regular[i]:
            result[system]["regular_rgb"] = [r["rgb"] for r in regular[i]]
        if case["kind"] in ("diagnostic", "game"):
            result[system]["frames"] = trace
        try:
            assess(case, trace, system, regular[i])
        except ValueError as error:
            result[system].update(status="fail", reason=str(error))
    if case["kind"] == "game":
        for frame, (a,b) in enumerate(zip(*rows), 1):
            if a["bytes"] != b["bytes"] or (frame >= case["first_pixel_check"] and a["rgb"] != b["rgb"]):
                result["comparison"] = f"first mismatch at frame {frame}"
                break
    if case["kind"] == "image":
        try:
            assess({**case, "rgb": "0"*64}, rows[0], "pocket")
        except ValueError:
            result["wrong_reference_rejected"] = True
        else:
            raise ValueError("wrong reference passed")


def main():
    cases = PLAN["cases"]
    required = {"mooneye-daa", "mooneye-ei_sequence", "mooneye-if_ie_registers", "mooneye-tim00",
                "gb-pong", "dmg-acid2", "banks", "interrupts", "window", "sprites"}
    require({c["id"] for c in cases} == required and len(cases) == len(required), "missing or duplicate cases")
    require(PLAN["system"] == "DMG" and PLAN["startup"] == "dmg-entry-v1", "wrong system")
    checked(Path("examples/diagnostics/src/lib.rs"), PLAN["sources"]["diagnostics_sha256"])
    dashboard = []
    lines = ["# DMG compatibility", "", "Hardware is pending without direct device observations.", "",
             "| Case | Behavior | Pocket | PyBoy | Comparison | Chromatic | Nintendo DMG |",
             "| --- | --- | --- | --- | --- | --- | --- |"]
    failed = False
    for case in cases:
        result = dict(case=case, system="DMG", target=PLAN["target"], reference=PLAN["reference"], startup=PLAN["startup"], comparison="pass",
                      chromatic="pending", nintendo_dmg="pending")
        try:
            run(case, result)
        except (OSError, ValueError, KeyError, IndexError, RuntimeError, subprocess.TimeoutExpired) as error:
            result["comparison"] = str(error)
            for key in ("pocket", "pyboy"):
                result.setdefault(key, {"status": "blocked", "reason": "case could not run"})
        a,b = result["pocket"]["status"], result["pyboy"]["status"]
        if a != "pass" or b != "pass":
            result["comparison"] = "failed" if result["comparison"] == "pass" else result["comparison"]
        failed |= result["comparison"] != "pass"
        name = case["id"]
        path = OUT / (name+".json")
        path.write_text(json.dumps(result, separators=(",",":"))+"\n")
        dashboard.append(dict(id=name, evidence=path.name, sha256=sha256(path.read_bytes()).hexdigest(),
                              pocket=a, pyboy=b, comparison=result["comparison"], chromatic="pending", nintendo_dmg="pending"))
        lines.append(f'| [{name}]({path.name}) | {case["behavior"]} | {a} | {b} | {result["comparison"]} | pending | pending |')
    (OUT/"dashboard.json").write_text(json.dumps(dict(system="DMG", manifest=sha256(MANIFEST.read_bytes()).hexdigest(),
                                                       sources=PLAN["sources"], startup=PLAN["startup"], reference=PLAN["reference"], cases=dashboard), indent=2)+"\n")
    (OUT/"DASHBOARD.md").write_text("\n".join(lines)+"\n")
    print("\n".join(lines))
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
