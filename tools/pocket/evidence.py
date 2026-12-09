"""Collect only scripted Pocket evidence. Private session bundles never leave raw/."""
from collections import Counter
from hashlib import sha256
from functools import lru_cache
import json
import os
from pathlib import Path
import platform
import re
import struct
import subprocess
import sys
import time
import zlib

from jsonschema import Draft202012Validator

SCHEMA = Draft202012Validator(json.loads(Path("compatibility/rgb-pocket/contracts.schema.json").read_text()))
ROLES = ("named", "faulty")
FILES = {"games.json": "games.*/games.json", "memory.json": "session.*/memory.json",
         "inspection.json": "inspect.*/summary.json", "mcp.json": "mcp.*/summary.json"}
for role in ROLES:
    FILES[f"{role}/replay.json"] = f"mcp.*/{role}/replay.json"
    for n in range(1, 21):
        for ext in ("json", "png"):
            name = f"{role}/frame-{n}.{ext}"
            FILES[name] = "mcp.*/" + name


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def read(path):
    require(path.is_file() and not path.is_symlink() and path.stat().st_size <= 2_000_000,
            "invalid scripted evidence file")
    return path.read_bytes()


def load(path):
    return json.loads(read(path))


CONTROLS = set("pause resume start set_buttons step_frame".split())
TOOLS = CONTROLS | set("sessions history capture screen read_memory list_objects get_object release_capture replay_log".split())
RESULTS = set(("ok capture_expired closed duplicate_request forbidden frame_evicted invalid_arguments "
               "invalid_range invalid_transition memory_unavailable missing_descriptor no_completed_frame "
               "not_ready pin_limit stale_run unknown_object unknown_rom wrong_session").split())
FIELDS = set(("buttons checkpoint checks cycle frame frames gray_sha256 held irq_line lantern lcdc map_sha256 "
              "pc pixel plate pyboy_boot ready rejected rgb_sha256 rom_sha256 shift vblank_interrupts "
              "commit_lines extended faulty first_open_cycle first_open_frame first_open_rgb named trace_sha256 "
              "retained rss_kib").split())
LABELS = {"map", "rgb"} | {x["checkpoint"] for x in load(Path("docs/journal/P02/replay.json"))["checks"]}


def summary(value):
    if isinstance(value, dict):
        require(value.keys() <= FIELDS, "unexpected summary field")
        for v in value.values():
            summary(v)
    elif isinstance(value, list):
        for v in value:
            summary(v)
    elif isinstance(value, str):
        require(value in LABELS or re.fullmatch("[a-f0-9]{64}", value), "unexpected summary text")
    else:
        require(value is None or type(value) is int, "unexpected summary data")


@lru_cache(maxsize=12)
def rgb_pixels(data):
    # Only the RGB encoder's three chunk types are safe to retain. In particular
    # reject text, arbitrary attachments and anything after the end marker.
    require(data.startswith(b"\x89PNG\r\n\x1a\n"), "invalid PNG")
    offset = 8
    chunks = []
    stream = bytearray()
    while offset + 12 <= len(data):
        size, kind = struct.unpack_from(">I4s", data, offset)
        end = offset + 8 + size
        block = data[offset+8:end]
        require(end + 4 <= len(data) and zlib.crc32(kind + block) == int.from_bytes(data[end:end+4], "big"),
                "bad PNG chunk")
        if kind == b"IHDR":
            require(block == struct.pack(">IIBBBBB", 160, 144, 8, 2, 0, 0, 0), "bad image format")
        elif kind == b"IDAT":
            stream.extend(block)
        else:
            require(kind == b"IEND" and not block, "unexpected image metadata")
        chunks.append(kind)
        offset = end + 4
    require(offset == len(data) and chunks == [b"IHDR"] + [b"IDAT"] * (len(chunks)-2) + [b"IEND"],
            "bad PNG layout")
    decoder = zlib.decompressobj()
    size = 144 * (1 + 160 * 3)
    rows = decoder.decompress(stream, size + 1)
    require(len(rows) == size and decoder.eof and not decoder.unused_data, "wrong image size or trailing data")
    # Undo PNG row filters for this fixed RGB8, non-interlaced format.
    pixels = bytearray()
    prior = bytearray(480)
    for start in range(0, size, 481):
        mode = rows[start]
        require(mode <= 4, "invalid PNG row filter")
        row = bytearray(rows[start+1:start+481])
        for i, byte in enumerate(row):
            left = row[i-3] if i >= 3 else 0
            up = prior[i]
            if mode == 4:
                corner = prior[i-3] if i >= 3 else 0
                estimate = left + up - corner
                prediction = min((left, up, corner), key=lambda v: abs(estimate-v))
            else:
                prediction = (0, left, up, (left + up) // 2)[mode]
            row[i] = (byte + prediction) & 255
        pixels.extend(row)
        prior = row
    return bytes(pixels)


def picture(data):
    return sha256(rgb_pixels(data)).hexdigest()


def check(name, data):
    if name.endswith(".png"):
        return picture(data)
    value = json.loads(data)
    if name == "mcp.json":
        require(set(value) == {"calls", "outcomes", "first_open_frame"} and value["first_open_frame"] == 16,
                "unexpected MCP report")
        counts = Counter()
        for tool, outcome in value["outcomes"]:
            require(tool in TOOLS and outcome in RESULTS, "unexpected tool or result")
            counts[tool] += 1
        require(dict(counts) == value["calls"], "incorrect call counts")
    elif "/" not in name:
        summary(value)
    else:
        SCHEMA.validate(value)
        require(re.fullmatch("[0-9a-f]{64}", value["engine_revision"]), "invalid engine revision")
        if name.endswith("/replay.json"):
            require("checkpoints" in value and all(c["observation"] == f'frame-{c["frame"]}.json'
                                                   for c in value["checkpoints"]), "unexpected observation path")
        else:
            require("memory_sha256" in value["machine"], "private observation")
            require(value["screen"]["png"] == Path(name).with_suffix(".png").name, "unexpected image path")
            require(all(r["reason"] in {"unsupported_io", "unsupported_dma", "no_cartridge_ram", "unusable"}
                        for r in value["machine"]["unavailable"]), "unexpected memory reason")
            game = value["game"]
            if game["available"]:
                require({k: set(v) for k, v in game["objects"].items()} == {"door": {"open"}, "player": {"x", "y"}},
                        "unexpected game fields")
            else:
                require(game["reason"] == "absent_publication", "unexpected game reason")
            for key in ("session", "run", "capture"):
                require(re.fullmatch(key + "-[a-f0-9-]{1,64}", value[key + "_id"]), "unexpected handle")


def collect(run, stage, status, started):
    dest = run / "share"
    dest.mkdir(mode=0o700)
    records = {}
    for name, pattern in FILES.items():
        sources = list((run / "raw").glob(pattern))
        if not sources and status:
            continue
        require(len(sources) == 1, f"missing or ambiguous evidence for {name}")
        source = sources[0]
        require(source.resolve().is_relative_to((run / "raw").resolve()), "external evidence")
        data = read(source)
        check(name, data)
        if name.endswith(".json"):
            data = (json.dumps(json.loads(data), indent=2, sort_keys=True) + "\n").encode()
        output = dest / name
        output.parent.mkdir(exist_ok=True)
        output.write_bytes(data)
        records[name] = sha256(data).hexdigest()
    report = dict(version=1, stage=stage, result="failed" if status else "passed",
                  retention_days=30 if status else 14, revision=os.environ["RGB_POCKET_REVISION"],
                  platform=platform.system() + "-" + platform.machine(), start_unix=started,
                  elapsed_seconds=int(time.time()) - started, tokens=None, cost=None, pricing_basis=None,
                  tools={tool: subprocess.check_output([tool, "--version"], text=True).strip()
                         for tool in ("cargo", "rustc", "python3", "jq")},
                  files=records)
    (dest / "manifest.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")


PUBLIC_CASES = {model: {case["id"] for case in load(Path("compatibility/rgb-pocket") / f"{model}.json")["cases"]}
                for model in ("dmg", "cgb")}


def comparison_results(root):
    # Keep the case identities and verdicts, never raw errors or probe output.
    results = {}
    for model, names in PUBLIC_CASES.items():
        directory = root / f"{model}-results"
        require(not directory.is_symlink(), "linked comparison directory")
        dashboard = directory / "dashboard.json"
        if not dashboard.exists():
            continue
        rows = load(dashboard)["cases"]
        require(len(rows) == len(names) and {row["id"] for row in rows} == names, "wrong comparison cases")
        for row in rows:
            name = row["id"]
            data = read(directory / f"{name}.json")
            require(sha256(data).hexdigest() == row["sha256"], "wrong comparison digest")
            case = json.loads(data)
            require(case["case"]["id"] == name and case["system"] == model.upper()
                    and case["comparison"] == row["comparison"]
                    and all(case[key]["status"] == row[key] for key in ("pocket", "pyboy")),
                    "inconsistent comparison")
            verdict = "pass" if row["comparison"] == "pass" else "fail"
            if row["comparison"].startswith("missing or invalid fixture "):
                verdict = "missing_input"
            results[name] = dict(pocket=row["pocket"], pyboy=row["pyboy"], verdict=verdict, sha256=row["sha256"])
    return results


def verify_comparison(results, success):
    names = set().union(*PUBLIC_CASES.values())
    require(isinstance(results, dict) and results.keys() <= names, "invalid comparison cases")
    for row in results.values():
        require(set(row) == {"pocket", "pyboy", "verdict", "sha256"}
                and row["pocket"] in ("pass", "fail", "blocked") and row["pyboy"] in ("pass", "fail", "blocked")
                and row["verdict"] in ("pass", "fail", "missing_input")
                and re.fullmatch("[0-9a-f]{64}", row["sha256"]), "invalid comparison result")
    if success:
        require(results.keys() == names and all(r["pocket"] == r["pyboy"] == r["verdict"] == "pass"
                                                for r in results.values()), "incomplete comparison")


def verify(dest, status):
    report = load(dest / "manifest.json")
    require(set(report) - {"compatibility"} == {"version", "stage", "result", "retention_days", "revision", "platform",
                            "start_unix", "elapsed_seconds", "tokens", "cost", "pricing_basis", "tools", "files"}
            and report["version"] == 1 and all(report[k] is None for k in ("tokens", "cost", "pricing_basis"))
            and all(type(report[k]) is int and report[k] >= 0 for k in ("start_unix", "elapsed_seconds"))
            and report["platform"] in {"Darwin-arm64", "Darwin-x86_64", "Linux-x86_64"}
            and report["stage"] in "inputs host contracts games session inspect mcp ffi replay evidence compatibility complete".split()
            and isinstance(report["files"], dict), "unexpected manifest")
    require(set(report["tools"]) == {"cargo", "rustc", "python3", "jq"}
            and all(re.fullmatch(r"[a-zA-Z0-9 .()+_-]{1,100}", v) for v in report["tools"].values()),
            "invalid tool metadata")
    if os.environ.get("RGB_POCKET_CI") == "1":
        require(report["platform"] == "Linux-x86_64" and all(
            subprocess.check_output([tool, "--version"], text=True).strip() == version
            for tool, version in report["tools"].items()), "unexpected CI tools")
    require(report["retention_days"] == (30 if status else 14), "incorrect retention")
    require(report["result"] == ("failed" if status else "passed"), "incorrect result")
    require(re.fullmatch("[a-f0-9]{40}", report["revision"]), "invalid revision")
    require(report["revision"] == os.environ.get("RGB_POCKET_REVISION", report["revision"]), "wrong revision")
    expected = set(report["files"])
    require(expected <= FILES.keys(), "unapproved artifact")
    actual = set()
    for p in dest.rglob("*"):
        require(not p.is_symlink(), "symlink in share directory")
        if p.is_dir():
            require(p.relative_to(dest).as_posix() in ROLES, "unexpected directory")
        else:
            actual.add(p.relative_to(dest).as_posix())
    require(actual == expected | {"manifest.json"}, "unlisted or missing artifact")
    for name, digest in report["files"].items():
        data = read(dest / name)
        require(sha256(data).hexdigest() == digest, f"corrupt {name}")
        rgb = check(name, data)
        if rgb:
            obs = Path(name).with_suffix(".json")
            require(obs.as_posix() in expected and rgb == load(dest / obs)["screen"]["rgb_sha256"],
                    f"picture differs from observation for {name}")
    require((report["stage"] == "complete") == (not status), "incorrect stage")
    if "compatibility" in report or report["stage"] == "compatibility":
        require(report["stage"] in ("complete", "compatibility"), "unexpected comparison")
        verify_comparison(report.get("compatibility"), not status)
    if report["stage"] in ("complete", "compatibility"):
        require(expected == FILES.keys(), "incomplete suite")
        summary = load(dest / "mcp.json")
        require(set(summary["calls"]) == TOOLS and all([t, "forbidden"] in summary["outcomes"] for t in CONTROLS),
                "missing authorization probe")
        require(load(dest / "games.json")["rejected"] == {"pixel": [4, "rgb"], "shift": [3, "map"]},
                "missing gameplay probes")
        inspection = load(dest / "inspection.json")
        for role in ROLES:
            replay = load(dest / role / "replay.json")
            require([c["frame"] for c in replay["checkpoints"]] == list(range(1, 21)), "missing frames")
            for point in replay["checkpoints"]:
                observation = load(dest / role / point["observation"])
                for field in ("rom_sha256", "descriptor_sha256", "engine_revision", "startup_profile", "system"):
                    require(observation[field] == replay[field], "mixed replay identities")
                require(all(point[k] == observation[k] for k in ("frame", "cycle")), "wrong checkpoint")
                if point["frame"] in (15, 16):
                    opened = observation["game"]["objects"]["door"]["open"]["value"]
                    require(opened is (point["frame"] == 16), "missing transition")
                if point["frame"] == 16:
                    require(observation["screen"]["rgb_sha256"] == inspection[role]["first_open_rgb"],
                            "wrong door picture")
        require(inspection["named"]["first_open_rgb"] != inspection["faulty"]["first_open_rgb"],
                "missed redraw went undetected")
    print(f"Verified {len(expected)} selected files, {report['result']}, {report['retention_days']} days.")
    return report


def select(source, status, comparison, dest, dashboards):
    # The reviewed verifier receives the two outcomes from the runner. Never
    # let a candidate weaken the checks on a completed scripted recording.
    require(comparison in ("success", "failure", "skipped", "cancelled"), "unknown comparison outcome")
    report = verify(source, status)
    require(report["stage"] != "compatibility" and "compatibility" not in report, "unexpected scripted stage")
    if not status:
        report["compatibility"] = comparison_results(dashboards)
        if comparison != "success":
            report.update(stage="compatibility", result="failed", retention_days=30)
            status = 1
    for name in report["files"]:
        output = dest / name
        output.parent.mkdir(exist_ok=True)
        output.write_bytes(read(source / name))
    (dest / "manifest.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    verify(dest, status)


if __name__ == "__main__":
    if sys.argv[1] == "collect":
        collect(Path(sys.argv[2]), sys.argv[3], int(sys.argv[4]), int(sys.argv[5]))
    elif sys.argv[1] == "verify":
        verify(Path(sys.argv[2]), int(sys.argv[3]))
    elif sys.argv[1] == "select":
        select(Path(sys.argv[2]), int(sys.argv[3]), sys.argv[4], Path(sys.argv[5]), Path(sys.argv[6]))
    else:
        raise SystemExit("Expected collect, verify or select")
