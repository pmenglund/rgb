"""Run only the reviewed DMG and CGB cases and emit a separate per-platform dashboard."""
from hashlib import sha256
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import zlib

from comparison import compare, require
from hardware import DEVICES, reviewed_observations
from life_oracle import generations


def checked(path, digest):
    require(path.is_file() and not path.is_symlink() and path.stat().st_size <= 131072,
            f"missing or invalid fixture {path.name}")
    data = path.read_bytes()
    require(sha256(data).hexdigest() == digest, f"wrong digest for {path.name}")
    return data


def acid_reference(case):
    # Both pinned images use unfiltered rows. DMG uses two-bit grayscale,
    # CGB uses four-bit indices into the PNG palette.
    cgb = case["system"] == "CGB"
    png = checked(INPUT / ("reference-cgb.png" if cgb else "reference-dmg.png"), case["reference_png_sha256"])
    palette = b""
    offset, stream = 8, bytearray()
    while offset < len(png):
        size, kind = struct.unpack_from(">I4s", png, offset)
        if kind == b"PLTE":
            palette = png[offset+8:offset+8+size]
        if kind == b"IDAT":
            stream.extend(png[offset+8:offset+8+size])
        offset += size + 12
    rows = zlib.decompress(stream)
    stride = 81 if cgb else 41
    require(len(rows) == 144*stride and not any(rows[::stride]), "unexpected reference format")
    samples = (b for i,b in enumerate(rows) if i % stride)
    if cgb:
        rgb = b"".join(palette[3*index:3*index+3] for byte in samples for index in (byte>>4, byte&15))
    else:
        rgb = bytes(85 * ((byte >> shift) & 3) for byte in samples for shift in (6, 4, 2, 0) for _ in range(3))
    require(sha256(rgb).hexdigest() == case["rgb"], "wrong reference pixels")


def expected_image(name, active):
    if name in ("palette", "graphics"):
        pixels = bytearray(160*144*3)
        for y in range(8):
            for x in range(8):
                pos = 3*(160*y+x)
                if name == "palette":
                    pixels[pos+(2 if active else 0)] = 255
                elif x == (7 if active else 0):
                    pixels[pos+1] = 255
        return sha256(pixels).hexdigest()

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
        require(all(r["startup"] == case["system"].lower()+"-entry-v1" and r["frame"] == i
                    for i,r in enumerate(rows,1)), "wrong frame or startup")
    if case["kind"] == "registers":
        require(all(r["pc"] == case["pc"] and r["registers"] == case["registers"] for r in rows[-2:]),
                "terminal PC or Fibonacci registers differ")
    elif case["kind"] == "image":
        require(all(r["rgb"] == case["rgb"] for r in rows[-2:]), "reference image differs")
    elif case["kind"] == "life":
        expected = generations()
        for frame, generation in case["checkpoints"].items():
            row = rows[int(frame)-1]
            require(row["bytes"][0] & 128 and row["bytes"][1] == 0xd1,
                    f"wrong speed or display mode at frame {frame}")
            require(row["rgb"] == expected[generation], f"wrong cell ages at frame {frame}")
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


def life_differences(case, pocket, reference):
    samples = [n for n,(a,b) in enumerate(zip(pocket,reference),1) if a["rgb"] != b["rgb"]]
    require(samples == case["startup_differences"], f"unexpected differing samples {samples}")
    return samples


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
        if case["kind"] == "life":
            result[system]["frames"] = [trace[n-1] for n in sorted({1, *case["startup_differences"], *map(int,case["checkpoints"])})]
        if case["kind"] in ("diagnostic", "game"):
            result[system]["frames"] = trace
        try:
            assess(case, trace, system, regular[i])
        except ValueError as error:
            result[system].update(status="fail", reason=str(error))
    if case["kind"] == "life":
        result["expected_rgb"] = generations()
        result["different_samples"] = life_differences(case, *rows)
        changed = list(rows[1])
        changed[1] = {**changed[1], "rgb": "0"*64}
        try:
            life_differences(case, rows[0], changed)
        except ValueError:
            result["extra_difference_rejected"] = True
        else:
            raise ValueError("unexpected picture difference passed")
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


def hardware_cells(model, name, records, out):
    statuses, evidence, cells = {}, {}, []
    for device in DEVICES:
        field = "chromatic" if device == "Chromatic" else "nintendo_" + model.lower()
        record = records.get((model, device, name))
        if record is None:
            statuses[field] = "pending"
            cells.append("pending")
            continue
        path = out / f"{name}-{device.lower()}.json"
        data = (json.dumps(record, sort_keys=True, indent=2) + "\n").encode()
        path.write_bytes(data)
        statuses[field] = record["verdict"]
        evidence[field] = dict(path=path.name, sha256=sha256(data).hexdigest())
        label = record["verdict"] if record["first_difference"] is None else f'fail at {record["first_difference"]}'
        cells.append(f"[{label}]({path.name})")
    if evidence:
        statuses["hardware_evidence"] = evidence
    return statuses, " | ".join(cells)


def dashboard_for(model, records, root, runner=run):
    out = root / (model.lower()+"-results")
    out.mkdir()
    manifest = Path("compatibility/rgb-pocket") / (model.lower()+".json")
    plan = json.loads(manifest.read_bytes())
    cases = plan["cases"]
    required = {"mooneye-daa", "mooneye-ei_sequence", "mooneye-if_ie_registers", "mooneye-tim00",
                "gb-pong", "dmg-acid2", "banks", "interrupts", "window", "sprites"}
    if model == "CGB":
        required = {"cgb-acid2", "gbc-conway", "palette", "graphics"}
    require({c["id"] for c in cases} == required and len(cases) == len(required), "missing or duplicate cases")
    require(plan["system"] == model and plan["startup"] == model.lower()+"-entry-v1", "wrong system")
    checked(Path("examples/diagnostics/src/lib.rs"), plan["sources"]["diagnostics_sha256"])
    dashboard = []
    note = "[Hardware checks](../HARDWARE.md) await direct device observations."
    if any(system == model for system, _, _ in records):
        note = "Linked [hardware results](../HARDWARE.md) apply only to the recorded device and regular ROM."
    lines = [f"# {model} compatibility", "", note, "",
             f"| Case | Behavior | Pocket | PyBoy | Comparison | Chromatic | Nintendo {model} |",
             "| --- | --- | --- | --- | --- | --- | --- |"]
    failed = False
    for case in cases:
        case = {**case, "system":model}
        hardware, cells = hardware_cells(model, case["id"], records, out)
        result = dict(case=case, system=model, target=plan["target"], reference=plan["reference"], startup=plan["startup"], comparison="pass",
                      **hardware)
        try:
            runner(case, result)
        except (OSError, ValueError, KeyError, IndexError, RuntimeError, subprocess.TimeoutExpired) as error:
            result["comparison"] = str(error)
            for key in ("pocket", "pyboy"):
                result.setdefault(key, {"status": "blocked", "reason": "case could not run"})
        a,b = result["pocket"]["status"], result["pyboy"]["status"]
        if a != "pass" or b != "pass":
            result["comparison"] = "failed" if result["comparison"] == "pass" else result["comparison"]
        failed |= result["comparison"] != "pass"
        name = case["id"]
        path = out / (name+".json")
        path.write_text(json.dumps(result, separators=(",",":"))+"\n")
        dashboard.append(dict(id=name, evidence=path.name, sha256=sha256(path.read_bytes()).hexdigest(),
                              pocket=a, pyboy=b, comparison=result["comparison"], **hardware))
        lines.append(f'| [{name}]({path.name}) | {case["behavior"]} | {a} | {b} | {result["comparison"]} | {cells} |')
    (out/"dashboard.json").write_text(json.dumps(dict(system=model, manifest=sha256(manifest.read_bytes()).hexdigest(),
                                                       sources=plan["sources"], startup=plan["startup"], reference=plan["reference"], cases=dashboard), indent=2)+"\n")
    (out/"DASHBOARD.md").write_text("\n".join(lines)+"\n")
    print("\n".join(lines))
    return int(failed)


if __name__ == "__main__":
    PROBE, INPUT, ROOT = map(Path, sys.argv[1:])
    records = reviewed_observations()
    sys.exit(any([dashboard_for("DMG", records, ROOT), dashboard_for("CGB", records, ROOT)]))
